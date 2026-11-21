#!/usr/bin/env python3
"""Differential oracle for WXR import (`WP_Import` in `wordpress-importer.0.9.7.zip`)
and WXR round-trip export parity (SPEC §6.19).

Creates two fresh, isolated probe databases in the current worktree's harness
instance (one for PHP WordPress + `wordpress-importer.0.9.7.zip`, one for
`wprs`), installs identical fresh sites on both, runs the same WXR imports on
both, and compares every resulting database table row-by-row:
  - wp_users (verifying wprs sets empty `user_pass` for imported users per §6.19)
  - wp_usermeta
  - wp_terms
  - wp_term_taxonomy (including deferred `count`)
  - wp_termmeta (comparing decoded structured PHP vs JSON values)
  - wp_posts (including `import_id`, `post_parent` backfill, `comment_count`, `nav_menu_item`)
  - wp_postmeta (comparing decoded structured PHP vs JSON values, `_edit_last`, `_thumbnail_id`)
  - wp_term_relationships
  - wp_comments (including `ksort` ordering, parent/user_id remapping, `wp_rel_ugc`)
  - wp_commentmeta
  - wp_options (`sticky_posts`, `category_children`)

Also tests:
  - Official 609 KiB `themeunittestdata.wordpress.xml` differential import vs PHP.
  - WXR 1.0 author extraction and `domain="tag"` -> `post_tag` mapping.
  - Local attachment metadata import (`--import-attachment-metadata`) with
    `_wp_attachment_metadata` JSON conversion, `_thumbnail_id` remapping, and
    explicit refusal of `--fetch-attachments`.
  - Round-trip `export_wp()` -> `wprs import` -> `export_wp()` parity.
"""

import difflib
import http.client
import json
import os
import re
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.parse
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'harness'))
import compare  # noqa: E402
import instance  # noqa: E402
import runner  # noqa: E402

native = runner.native

IMPORTER_ZIP = runner.SHARED / 'downloads' / 'wordpress-importer.0.9.7.zip'
UNIT_WXR = runner.SHARED / 'downloads' / 'themeunittestdata.wordpress.xml'


RICH_WXR_12 = r'''<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wfw="http://wellformedweb.org/CommentAPI/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.2/"
>
<channel>
  <title>Source Site</title>
  <link>http://old.example.test</link>
  <description>Source description</description>
  <wp:wxr_version>1.2</wp:wxr_version>
  <wp:base_site_url>http://old.example.test</wp:base_site_url>
  <wp:base_blog_url>http://old.example.test</wp:base_blog_url>

  <wp:author>
    <wp:author_id>10</wp:author_id>
    <wp:author_login><![CDATA[alice]]></wp:author_login>
    <wp:author_email><![CDATA[alice@example.test]]></wp:author_email>
    <wp:author_display_name><![CDATA[Alice Author]]></wp:author_display_name>
    <wp:author_first_name><![CDATA[Alice]]></wp:author_first_name>
    <wp:author_last_name><![CDATA[Smith]]></wp:author_last_name>
  </wp:author>
  <wp:author>
    <wp:author_id>11</wp:author_id>
    <wp:author_login><![CDATA[bob]]></wp:author_login>
    <wp:author_email><![CDATA[alice@example.test]]></wp:author_email>
    <wp:author_display_name><![CDATA[Bob Mapped]]></wp:author_display_name>
    <wp:author_first_name><![CDATA[Bob]]></wp:author_first_name>
    <wp:author_last_name><![CDATA[Jones]]></wp:author_last_name>
  </wp:author>
  <wp:author>
    <wp:author_id>12</wp:author_id>
    <wp:author_login><![CDATA[carol]]></wp:author_login>
    <wp:author_email><![CDATA[carol@example.test]]></wp:author_email>
    <wp:author_display_name><![CDATA[Carol Renamed]]></wp:author_display_name>
    <wp:author_first_name><![CDATA[Carol]]></wp:author_first_name>
    <wp:author_last_name><![CDATA[Lee]]></wp:author_last_name>
  </wp:author>
  <wp:author>
    <wp:author_id>13</wp:author_id>
    <wp:author_login><![CDATA[admin]]></wp:author_login>
    <wp:author_email><![CDATA[admin-dup@example.test]]></wp:author_email>
    <wp:author_display_name><![CDATA[Duplicate Admin]]></wp:author_display_name>
    <wp:author_first_name></wp:author_first_name>
    <wp:author_last_name></wp:author_last_name>
  </wp:author>

  <wp:category>
    <wp:term_id>20</wp:term_id>
    <wp:category_nicename><![CDATA[news]]></wp:category_nicename>
    <wp:category_parent><![CDATA[]]></wp:category_parent>
    <wp:cat_name><![CDATA[News & Updates]]></wp:cat_name>
    <wp:category_description><![CDATA[Top news]]></wp:category_description>
    <wp:termmeta>
      <wp:meta_key><![CDATA[cat_color]]></wp:meta_key>
      <wp:meta_value><![CDATA[#ff0000]]></wp:meta_value>
    </wp:termmeta>
    <wp:termmeta>
      <wp:meta_key><![CDATA[cat_struct]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:2:{s:4:"rank";i:1;s:4:"tags";a:2:{i:0;s:3:"top";i:1;s:5:"front";}}]]></wp:meta_value>
    </wp:termmeta>
    <wp:termmeta>
      <wp:meta_key><![CDATA[cat_obj]]></wp:meta_key>
      <wp:meta_value><![CDATA[O:6:"Custom":1:{s:3:"key";s:3:"val";}]]></wp:meta_value>
    </wp:termmeta>
  </wp:category>
  <wp:category>
    <wp:term_id>21</wp:term_id>
    <wp:category_nicename><![CDATA[local-news]]></wp:category_nicename>
    <wp:category_parent><![CDATA[news]]></wp:category_parent>
    <wp:cat_name><![CDATA[Local News]]></wp:cat_name>
    <wp:category_description><![CDATA[Child category]]></wp:category_description>
  </wp:category>

  <wp:tag>
    <wp:term_id>30</wp:term_id>
    <wp:tag_slug><![CDATA[rust]]></wp:tag_slug>
    <wp:tag_name><![CDATA[Rust]]></wp:tag_name>
    <wp:tag_description><![CDATA[Rust lang]]></wp:tag_description>
    <wp:termmeta>
      <wp:meta_key><![CDATA[tag_meta]]></wp:meta_key>
      <wp:meta_value><![CDATA[hello]]></wp:meta_value>
    </wp:termmeta>
  </wp:tag>

  <wp:term>
    <wp:term_id>40</wp:term_id>
    <wp:term_taxonomy><![CDATA[nav_menu]]></wp:term_taxonomy>
    <wp:term_slug><![CDATA[primary-menu]]></wp:term_slug>
    <wp:term_parent><![CDATA[]]></wp:term_parent>
    <wp:term_name><![CDATA[Primary Menu]]></wp:term_name>
  </wp:term>
  <wp:term>
    <wp:term_id>41</wp:term_id>
    <wp:term_taxonomy><![CDATA[unregistered_tax]]></wp:term_taxonomy>
    <wp:term_slug><![CDATA[ignored]]></wp:term_slug>
    <wp:term_parent><![CDATA[]]></wp:term_parent>
    <wp:term_name><![CDATA[Ignored Tax]]></wp:term_name>
  </wp:term>

  <!-- Child page appears BEFORE its parent to exercise backfill_parents() -->
  <item>
    <title><![CDATA[Child Page]]></title>
    <link>http://old.example.test/parent-page/child-page/</link>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/?page_id=201</guid>
    <content:encoded><![CDATA[<p>Child body</p>]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>201</wp:post_id>
    <wp:post_date><![CDATA[2025-02-01 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-02-01 10:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[closed]]></wp:comment_status>
    <wp:ping_status><![CDATA[closed]]></wp:ping_status>
    <wp:post_name><![CDATA[child-page]]></wp:post_name>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_parent>200</wp:post_parent>
    <wp:menu_order>2</wp:menu_order>
    <wp:post_type><![CDATA[page]]></wp:post_type>
    <wp:post_password><![CDATA[]]></wp:post_password>
    <wp:is_sticky>0</wp:is_sticky>
  </item>

  <item>
    <title><![CDATA[Parent Page]]></title>
    <link>http://old.example.test/parent-page/</link>
    <dc:creator><![CDATA[bob]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/?page_id=200</guid>
    <content:encoded><![CDATA[<p>Parent body</p>]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>200</wp:post_id>
    <wp:post_date><![CDATA[2025-01-15 09:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-01-15 09:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[closed]]></wp:comment_status>
    <wp:ping_status><![CDATA[closed]]></wp:ping_status>
    <wp:post_name><![CDATA[parent-page]]></wp:post_name>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>1</wp:menu_order>
    <wp:post_type><![CDATA[page]]></wp:post_type>
    <wp:post_password><![CDATA[]]></wp:post_password>
    <wp:is_sticky>0</wp:is_sticky>
  </item>

  <!-- Sticky post with comments (out-of-order IDs + parent + link), terms, and meta -->
  <item>
    <title><![CDATA[Sticky Story]]></title>
    <link>http://old.example.test/sticky-story/</link>
    <dc:creator><![CDATA[carol]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/?p=105</guid>
    <content:encoded><![CDATA[<!-- wp:paragraph --><p>Hello from WXR!</p><!-- /wp:paragraph -->]]></content:encoded>
    <excerpt:encoded><![CDATA[Short summary]]></excerpt:encoded>
    <wp:post_id>105</wp:post_id>
    <wp:post_date><![CDATA[2025-03-10 12:30:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-10 12:30:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[open]]></wp:comment_status>
    <wp:ping_status><![CDATA[open]]></wp:ping_status>
    <wp:post_name><![CDATA[sticky-story]]></wp:post_name>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <wp:post_password><![CDATA[]]></wp:post_password>
    <wp:is_sticky>1</wp:is_sticky>
    <category domain="category" nicename="local-news"><![CDATA[Local News]]></category>
    <category domain="post_tag" nicename="rust"><![CDATA[Rust]]></category>
    <category domain="post_tag" nicename="inline-tag"><![CDATA[Inline Tag]]></category>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_edit_last]]></wp:meta_key>
      <wp:meta_value><![CDATA[10]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_edit_lock]]></wp:meta_key>
      <wp:meta_value><![CDATA[1700000000:10]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[custom_scalar]]></wp:meta_key>
      <wp:meta_value><![CDATA[plain value]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[custom_array]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:2:{s:1:"a";i:42;s:1:"b";b:1;}]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[custom_obj]]></wp:meta_key>
      <wp:meta_value><![CDATA[O:7:"MyClass":1:{s:1:"x";s:2:"ok";}]]></wp:meta_value>
    </wp:postmeta>
    <!-- Reply appears BEFORE parent comment in XML to test ksort() -->
    <wp:comment>
      <wp:comment_id>9</wp:comment_id>
      <wp:comment_author><![CDATA[Alice Author]]></wp:comment_author>
      <wp:comment_author_email><![CDATA[alice@example.test]]></wp:comment_author_email>
      <wp:comment_author_url><![CDATA[http://alice.example.test]]></wp:comment_author_url>
      <wp:comment_author_IP><![CDATA[127.0.0.1]]></wp:comment_author_IP>
      <wp:comment_date><![CDATA[2025-03-11 08:00:00]]></wp:comment_date>
      <wp:comment_date_gmt><![CDATA[2025-03-11 08:00:00]]></wp:comment_date_gmt>
      <wp:comment_content><![CDATA[Thanks for the comment!]]></wp:comment_content>
      <wp:comment_approved><![CDATA[1]]></wp:comment_approved>
      <wp:comment_type><![CDATA[comment]]></wp:comment_type>
      <wp:comment_parent>5</wp:comment_parent>
      <wp:comment_user_id>10</wp:comment_user_id>
    </wp:comment>
    <wp:comment>
      <wp:comment_id>5</wp:comment_id>
      <wp:comment_author><![CDATA[Guest Visitor]]></wp:comment_author>
      <wp:comment_author_email><![CDATA[guest@example.test]]></wp:comment_author_email>
      <wp:comment_author_url><![CDATA[https://guest.example.test]]></wp:comment_author_url>
      <wp:comment_author_IP><![CDATA[192.0.2.5]]></wp:comment_author_IP>
      <wp:comment_date><![CDATA[2025-03-10 15:00:00]]></wp:comment_date>
      <wp:comment_date_gmt><![CDATA[2025-03-10 15:00:00]]></wp:comment_date_gmt>
      <wp:comment_content><![CDATA[Nice post, see <a href="https://example.org">here</a>!]]></wp:comment_content>
      <wp:comment_approved><![CDATA[1]]></wp:comment_approved>
      <wp:comment_type><![CDATA[comment]]></wp:comment_type>
      <wp:comment_parent>0</wp:comment_parent>
      <wp:comment_user_id>0</wp:comment_user_id>
      <wp:commentmeta>
        <wp:meta_key><![CDATA[cmeta_arr]]></wp:meta_key>
        <wp:meta_value><![CDATA[a:1:{s:4:"flag";s:3:"yes";}]]></wp:meta_value>
      </wp:commentmeta>
    </wp:comment>
    <wp:comment>
      <wp:comment_id>12</wp:comment_id>
      <wp:comment_author><![CDATA[Pending User]]></wp:comment_author>
      <wp:comment_author_email><![CDATA[pending@example.test]]></wp:comment_author_email>
      <wp:comment_author_url></wp:comment_author_url>
      <wp:comment_author_IP><![CDATA[192.0.2.9]]></wp:comment_author_IP>
      <wp:comment_date><![CDATA[2025-03-12 09:00:00]]></wp:comment_date>
      <wp:comment_date_gmt><![CDATA[2025-03-12 09:00:00]]></wp:comment_date_gmt>
      <wp:comment_content><![CDATA[Awaiting moderation]]></wp:comment_content>
      <wp:comment_approved><![CDATA[0]]></wp:comment_approved>
      <wp:comment_type><![CDATA[comment]]></wp:comment_type>
      <wp:comment_parent>0</wp:comment_parent>
      <wp:comment_user_id>0</wp:comment_user_id>
    </wp:comment>
  </item>

  <!-- Private post (password must be cleared) & Draft & Auto-draft & Invalid post type -->
  <item>
    <title><![CDATA[Secret Note]]></title>
    <dc:creator><![CDATA[admin]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/?p=106</guid>
    <content:encoded><![CDATA[Private content]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>106</wp:post_id>
    <wp:post_date><![CDATA[2025-03-15 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-15 10:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[closed]]></wp:comment_status>
    <wp:ping_status><![CDATA[closed]]></wp:ping_status>
    <wp:post_name><![CDATA[secret-note]]></wp:post_name>
    <wp:status><![CDATA[private]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <wp:post_password><![CDATA[should-be-cleared]]></wp:post_password>
    <wp:is_sticky>0</wp:is_sticky>
  </item>

  <item>
    <title><![CDATA[Draft Post]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/?p=107</guid>
    <content:encoded><![CDATA[Draft body]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>107</wp:post_id>
    <wp:post_date><![CDATA[2025-03-16 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[0000-00-00 00:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[open]]></wp:comment_status>
    <wp:ping_status><![CDATA[open]]></wp:ping_status>
    <wp:post_name><![CDATA[]]></wp:post_name>
    <wp:status><![CDATA[draft]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <wp:post_password><![CDATA[]]></wp:post_password>
    <wp:is_sticky>0</wp:is_sticky>
  </item>

  <item>
    <title><![CDATA[Skipped Auto Draft]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false"></guid>
    <content:encoded><![CDATA[Never imported]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>108</wp:post_id>
    <wp:post_date><![CDATA[2025-03-17 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[0000-00-00 00:00:00]]></wp:post_date_gmt>
    <wp:status><![CDATA[auto-draft]]></wp:status>
    <wp:post_type><![CDATA[post]]></wp:post_type>
  </item>

  <item>
    <title><![CDATA[Unknown CPT]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <wp:post_id>109</wp:post_id>
    <wp:post_date><![CDATA[2025-03-18 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-18 10:00:00]]></wp:post_date_gmt>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_type><![CDATA[book_cpt]]></wp:post_type>
  </item>

  <!-- Attachment: skipped in default fetch_attachments=false mode -->
  <item>
    <title><![CDATA[Sample Photo]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false">http://old.example.test/wp-content/uploads/2025/03/sample.jpg</guid>
    <wp:post_id>300</wp:post_id>
    <wp:post_date><![CDATA[2025-03-19 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-19 10:00:00]]></wp:post_date_gmt>
    <wp:post_name><![CDATA[sample-photo]]></wp:post_name>
    <wp:status><![CDATA[inherit]]></wp:status>
    <wp:post_parent>105</wp:post_parent>
    <wp:post_type><![CDATA[attachment]]></wp:post_type>
    <wp:attachment_url><![CDATA[http://old.example.test/wp-content/uploads/2025/03/sample.jpg]]></wp:attachment_url>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_wp_attached_file]]></wp:meta_key>
      <wp:meta_value><![CDATA[2025/03/sample.jpg]]></wp:meta_value>
    </wp:postmeta>
  </item>

  <!-- Nav menu items: custom link + page link + child item -->
  <item>
    <title><![CDATA[External Home]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false"></guid>
    <content:encoded><![CDATA[]]></content:encoded>
    <excerpt:encoded><![CDATA[Home tip]]></excerpt:encoded>
    <wp:post_id>401</wp:post_id>
    <wp:post_date><![CDATA[2025-03-20 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-20 10:00:00]]></wp:post_date_gmt>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:menu_order>1</wp:menu_order>
    <wp:post_type><![CDATA[nav_menu_item]]></wp:post_type>
    <category domain="nav_menu" nicename="primary-menu"><![CDATA[Primary Menu]]></category>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_type]]></wp:meta_key>
      <wp:meta_value><![CDATA[custom]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_menu_item_parent]]></wp:meta_key>
      <wp:meta_value><![CDATA[0]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_object_id]]></wp:meta_key>
      <wp:meta_value><![CDATA[401]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_object]]></wp:meta_key>
      <wp:meta_value><![CDATA[custom]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_target]]></wp:meta_key>
      <wp:meta_value><![CDATA[_blank]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_classes]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:2:{i:0;s:4:"hero";i:1;s:3:"nav";}]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_xfn]]></wp:meta_key>
      <wp:meta_value><![CDATA[noopener]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_url]]></wp:meta_key>
      <wp:meta_value><![CDATA[https://example.org/]]></wp:meta_value>
    </wp:postmeta>
  </item>

  <item>
    <title><![CDATA[Parent Page]]></title>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <guid isPermaLink="false"></guid>
    <content:encoded><![CDATA[]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>402</wp:post_id>
    <wp:post_date><![CDATA[2025-03-20 10:01:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2025-03-20 10:01:00]]></wp:post_date_gmt>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:menu_order>2</wp:menu_order>
    <wp:post_type><![CDATA[nav_menu_item]]></wp:post_type>
    <category domain="nav_menu" nicename="primary-menu"><![CDATA[Primary Menu]]></category>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_type]]></wp:meta_key>
      <wp:meta_value><![CDATA[post_type]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_menu_item_parent]]></wp:meta_key>
      <wp:meta_value><![CDATA[401]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_object_id]]></wp:meta_key>
      <wp:meta_value><![CDATA[200]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_object]]></wp:meta_key>
      <wp:meta_value><![CDATA[page]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_target]]></wp:meta_key>
      <wp:meta_value><![CDATA[]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_classes]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:1:{i:0;s:0:"";}]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_xfn]]></wp:meta_key>
      <wp:meta_value><![CDATA[]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_menu_item_url]]></wp:meta_key>
      <wp:meta_value><![CDATA[]]></wp:meta_value>
    </wp:postmeta>
  </item>
</channel>
</rss>
'''

WXR_10 = r'''<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.0/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.0/"
>
<channel>
  <title>Legacy 1.0 Site</title>
  <wp:wxr_version>1.0</wp:wxr_version>
  <item>
    <title>Legacy Post</title>
    <dc:creator><![CDATA[legacyuser]]></dc:creator>
    <guid isPermaLink="false">http://legacy.test/?p=55</guid>
    <content:encoded><![CDATA[Legacy content]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>55</wp:post_id>
    <wp:post_date>2024-01-02 03:04:05</wp:post_date>
    <wp:post_date_gmt>2024-01-02 03:04:05</wp:post_date_gmt>
    <wp:comment_status>open</wp:comment_status>
    <wp:ping_status>open</wp:ping_status>
    <wp:post_name>legacy-post</wp:post_name>
    <wp:status>publish</wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type>post</wp:post_type>
    <wp:post_password></wp:post_password>
    <wp:is_sticky>0</wp:is_sticky>
    <category domain="tag" nicename="old-tag"><![CDATA[Old Tag]]></category>
  </item>
</channel>
</rss>
'''

ATTACHMENT_META_WXR = r'''<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.2/"
>
<channel>
  <title>Media Source</title>
  <wp:wxr_version>1.2</wp:wxr_version>
  <wp:base_site_url>http://media.example.test</wp:base_site_url>
  <wp:base_blog_url>http://media.example.test</wp:base_blog_url>
  <item>
    <title><![CDATA[Hero Banner]]></title>
    <dc:creator><![CDATA[admin]]></dc:creator>
    <guid isPermaLink="false">http://media.example.test/wp-content/uploads/2026/05/hero.jpg</guid>
    <content:encoded><![CDATA[]]></content:encoded>
    <excerpt:encoded><![CDATA[Banner caption]]></excerpt:encoded>
    <!-- Collides with Hello World (ID=1) so import assigns a new ID and _thumbnail_id must remap -->
    <wp:post_id>1</wp:post_id>
    <wp:post_date><![CDATA[2026-05-01 09:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2026-05-01 09:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[open]]></wp:comment_status>
    <wp:ping_status><![CDATA[closed]]></wp:ping_status>
    <wp:post_name><![CDATA[hero-banner]]></wp:post_name>
    <wp:status><![CDATA[inherit]]></wp:status>
    <wp:post_parent>500</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type><![CDATA[attachment]]></wp:post_type>
    <wp:attachment_url><![CDATA[http://media.example.test/wp-content/uploads/2026/05/hero.jpg]]></wp:attachment_url>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_wp_attached_file]]></wp:meta_key>
      <wp:meta_value><![CDATA[2026/05/hero.jpg]]></wp:meta_value>
    </wp:postmeta>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_wp_attachment_metadata]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:4:{s:5:"width";i:1200;s:6:"height";i:630;s:4:"file";s:16:"2026/05/hero.jpg";s:5:"sizes";a:1:{s:9:"thumbnail";a:4:{s:4:"file";s:16:"hero-150x150.jpg";s:5:"width";i:150;s:6:"height";i:150;s:9:"mime-type";s:10:"image/jpeg";}}}]]></wp:meta_value>
    </wp:postmeta>
  </item>
  <item>
    <title><![CDATA[Post With Featured Image]]></title>
    <dc:creator><![CDATA[admin]]></dc:creator>
    <guid isPermaLink="false">http://media.example.test/?p=500</guid>
    <content:encoded><![CDATA[<p>Featured story</p>]]></content:encoded>
    <excerpt:encoded><![CDATA[]]></excerpt:encoded>
    <wp:post_id>500</wp:post_id>
    <wp:post_date><![CDATA[2026-05-01 10:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2026-05-01 10:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[open]]></wp:comment_status>
    <wp:ping_status><![CDATA[open]]></wp:ping_status>
    <wp:post_name><![CDATA[post-with-featured-image]]></wp:post_name>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>0</wp:menu_order>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <wp:is_sticky>0</wp:is_sticky>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_thumbnail_id]]></wp:meta_key>
      <wp:meta_value><![CDATA[1]]></wp:meta_value>
    </wp:postmeta>
  </item>
</channel>
</rss>
'''


PHP_RUN_IMPORT = r'''<?php
define('WP_IMPORTING', true);
define('WP_LOAD_IMPORTERS', true);
$site = $argv[1];
$importer_dir = $argv[2];
$wxr_file = $argv[3];
$authors_spec = json_decode($argv[4], true);
$user_id = (int) $argv[5];

$_SERVER['HTTP_HOST'] = '127.0.0.1';
$_SERVER['REQUEST_URI'] = '/wp-admin/admin.php?import=wordpress';
$_SERVER['REQUEST_METHOD'] = 'POST';
$_SERVER['SERVER_PROTOCOL'] = 'HTTP/1.1';
$_SERVER['REMOTE_ADDR'] = '127.0.0.1';

require $site . '/wp-load.php';
require_once ABSPATH . 'wp-admin/includes/admin.php';
require_once ABSPATH . 'wp-admin/includes/import.php';
if (!class_exists('WP_Importer')) {
    require_once ABSPATH . 'wp-admin/includes/class-wp-importer.php';
}
require_once $importer_dir . '/wordpress-importer.php';

wp_set_current_user($user_id);
kses_remove_filters();

$importer = new WP_Import();
$importer->fetch_attachments = false;

$parsed = $importer->parse($wxr_file);
if (is_wp_error($parsed)) {
    fwrite(STDERR, "Parse error: " . $parsed->get_error_message() . "\n");
    exit(2);
}

$mode = $authors_spec['mode'] ?? 'skip';
if ($mode === 'create') {
    $importer->get_authors_from_import($parsed);
    $_POST['imported_authors'] = array_keys($importer->authors);
    $_POST['user_map'] = array();
    $_POST['user_new'] = array();
} elseif ($mode === 'map') {
    $_POST['imported_authors'] = array();
    $_POST['user_map'] = array();
    $_POST['user_new'] = array();
    foreach ($authors_spec['entries'] as $i => $e) {
        $_POST['imported_authors'][$i] = $e['old_login'];
        if (!empty($e['map_user_id'])) {
            $_POST['user_map'][$i] = (int) $e['map_user_id'];
        }
        if (!empty($e['new_user_login'])) {
            $_POST['user_new'][$i] = $e['new_user_login'];
        }
    }
}

ob_start();
$importer->import($wxr_file);
$output = ob_get_clean();
echo json_encode(array(
    'processed_posts' => $importer->processed_posts,
    'processed_terms' => $importer->processed_terms,
    'processed_menu_items' => $importer->processed_menu_items,
    'output_len' => strlen($output),
));
'''


PHP_DUMP_DB = r'''<?php
$host = $argv[1];
$port = (int) $argv[2];
$user = $argv[3];
$pass = $argv[4];
$db = $argv[5];
$prefix = $argv[6];
$side = $argv[7]; // 'php' or 'wprs'

$pdo = new PDO("mysql:host=$host;port=$port;dbname=$db;charset=utf8mb4", $user, $pass, array(
    PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
    PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
));

function normalize_val($v) {
    if ($v instanceof stdClass) {
        $props = array();
        foreach ((array)$v as $k => $val) {
            $props[$k] = normalize_val($val);
        }
        return array('__php_class' => 'stdClass', '__php_properties' => $props);
    }
    if (is_array($v)) {
        $out = array();
        foreach ($v as $k => $val) {
            $out[$k] = normalize_val($val);
        }
        return $out;
    }
    return $v;
}

function decode_meta($raw, $side) {
    if ($raw === null) return null;
    if ($side === 'php') {
        $trimmed = trim($raw);
        if ($trimmed === 'b:0;') return false;
        $un = @unserialize($trimmed);
        if ($un !== false) {
            return normalize_val($un);
        }
        return $raw;
    } else {
        if ($raw !== '' && ($raw[0] === '{' || $raw[0] === '[' || $raw[0] === '"')) {
            $dec = json_decode($raw, true);
            if (json_last_error() === JSON_ERROR_NONE) {
                return $dec;
            }
        }
        return $raw;
    }
}

$out = array();

$out['users'] = $pdo->query("SELECT ID, user_login, user_nicename, user_email, user_url, user_status, display_name, user_pass FROM {$prefix}users ORDER BY ID ASC")->fetchAll();
$um = $pdo->query("SELECT user_id, meta_key, meta_value FROM {$prefix}usermeta ORDER BY user_id ASC, meta_key ASC, umeta_id ASC")->fetchAll();
foreach ($um as &$r) { $r['meta_value'] = decode_meta($r['meta_value'], $side); }
$out['usermeta'] = $um;

$out['terms'] = $pdo->query("SELECT term_id, name, slug, term_group FROM {$prefix}terms ORDER BY term_id ASC")->fetchAll();
$out['term_taxonomy'] = $pdo->query("SELECT term_taxonomy_id, term_id, taxonomy, description, parent, count FROM {$prefix}term_taxonomy ORDER BY term_taxonomy_id ASC")->fetchAll();
$tm = $pdo->query("SELECT term_id, meta_key, meta_value FROM {$prefix}termmeta ORDER BY term_id ASC, meta_key ASC, meta_id ASC")->fetchAll();
foreach ($tm as &$r) { $r['meta_value'] = decode_meta($r['meta_value'], $side); }
$out['termmeta'] = $tm;

$out['posts'] = $pdo->query("SELECT ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, post_parent, guid, menu_order, post_type, post_mime_type, comment_count FROM {$prefix}posts ORDER BY ID ASC")->fetchAll();
$pm = $pdo->query("SELECT post_id, meta_key, meta_value FROM {$prefix}postmeta ORDER BY post_id ASC, meta_key ASC, meta_id ASC")->fetchAll();
foreach ($pm as &$r) { $r['meta_value'] = decode_meta($r['meta_value'], $side); }
$out['postmeta'] = $pm;

$out['term_relationships'] = $pdo->query("SELECT object_id, term_taxonomy_id, term_order FROM {$prefix}term_relationships ORDER BY object_id ASC, term_taxonomy_id ASC")->fetchAll();

$out['comments'] = $pdo->query("SELECT comment_ID, comment_post_ID, comment_author, comment_author_email, comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, comment_approved, comment_agent, comment_type, comment_parent, user_id FROM {$prefix}comments ORDER BY comment_ID ASC")->fetchAll();
$cm = $pdo->query("SELECT comment_id, meta_key, meta_value FROM {$prefix}commentmeta ORDER BY comment_id ASC, meta_key ASC, meta_id ASC")->fetchAll();
foreach ($cm as &$r) { $r['meta_value'] = decode_meta($r['meta_value'], $side); }
$out['commentmeta'] = $cm;

$opts = array();
foreach (array('sticky_posts', 'category_children') as $name) {
    $st = $pdo->prepare("SELECT option_value FROM {$prefix}options WHERE option_name = ?");
    $st->execute(array($name));
    $val = $st->fetchColumn();
    $opts[$name] = ($val === false) ? null : decode_meta($val, $side);
}
$out['options'] = $opts;

echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
'''


class ProbeEnv:
    """Pair of fresh installed PHP + wprs probe databases for differential WXR import."""

    def __init__(self, binary, config_path, importer_dir):
        self.binary = binary
        self.config_path = config_path
        self.importer_dir = importer_dir
        self.source = tomllib.loads(config_path.read_text())
        self.prefix = 'wp_'
        tag = re.sub('[^a-z0-9]', '', instance.NAME.lower())
        tok = secrets.token_hex(5)
        self.ref_db = f'wprs_wxr_ref_{tag}_{tok}'
        self.tgt_db = f'wprs_wxr_tgt_{tag}_{tok}'
        self.site_dir = runner.LOCAL / f'wxr-probe-site-{tok}'
        self.tgt_toml = runner.LOCAL / f'{self.tgt_db}.toml'
        self.created = []

    def __enter__(self):
        for db, user in [(self.ref_db, 'wprs_reference'), (self.tgt_db, 'wprs_test')]:
            native.sql(f'CREATE DATABASE `{db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci')
            self.created.append(db)
            native.sql(f"GRANT ALL ON `{db}`.* TO '{user}'@'127.0.0.1'")

        # Hard-link probe site pointing at ref_db.
        if self.site_dir.exists():
            shutil.rmtree(self.site_dir)
        for directory, _, files in os.walk(native.SITE):
            rel = os.path.relpath(directory, native.SITE)
            (self.site_dir / rel).mkdir(parents=True, exist_ok=True)
            for name in files:
                if rel == '.' and name in ('wp-config.php', 'wprs-native-health.txt'):
                    continue
                os.link(os.path.join(directory, name), self.site_dir / rel / name)
        cfg_lines = []
        for line in (native.SITE / 'wp-config.php').read_text().splitlines():
            if line.startswith("define('DB_NAME'"):
                line = f"define('DB_NAME', '{self.ref_db}');"
            elif line.startswith('$table_prefix'):
                line = f"$table_prefix = '{self.prefix}';"
            elif line.startswith("define('WP_HOME'"):
                line = "define('WP_HOME', 'http://wxr.example.test');"
            elif line.startswith("define('WP_SITEURL'"):
                line = "define('WP_SITEURL', 'http://wxr.example.test');"
            cfg_lines.append(line)
        native.private_file(self.site_dir / 'wp-config.php', '\n'.join(cfg_lines) + '\n')

        # Write target wprs.toml.
        db_settings = dict(self.source['database'], name=self.tgt_db, prefix=self.prefix)
        toml_lines = ['[database]'] + [f'{k} = {json.dumps(v)}' for k, v in db_settings.items()]
        toml_lines += ['[wordpress]'] + [f'{k} = {json.dumps(v)}' for k, v in self.source['wordpress'].items()]
        native.private_file(self.tgt_toml, '\n'.join(toml_lines) + '\n')

        # Install both fresh sites identically.
        self._install_php()
        self._install_wprs()
        return self

    def _install_php(self):
        php_install = r'''<?php
define('WP_INSTALLING', true);
$_SERVER['HTTP_HOST'] = 'wxr.example.test';
$_SERVER['REQUEST_URI'] = '/wp-admin/install.php';
$_SERVER['SERVER_PROTOCOL'] = 'HTTP/1.1';
require $argv[1] . '/wp-load.php';
require_once ABSPATH . 'wp-admin/includes/upgrade.php';
wp_install('WXR Probe', 'admin', 'admin@example.test', true, '', 'secret-pass', '');
'''
        res = subprocess.run([str(native.PHP), '-r', php_install[5:], str(self.site_dir)],
                             capture_output=True, text=True)
        if res.returncode != 0:
            raise RuntimeError(f'PHP wp_install failed: {res.stderr}\n{res.stdout}')

    def _install_wprs(self):
        res = subprocess.run(
            [str(self.binary), 'install', '--config', str(self.tgt_toml),
             '--url', 'http://wxr.example.test', '--title', 'WXR Probe',
             '--admin-user', 'admin', '--admin-email', 'admin@example.test',
             '--admin-password-stdin'],
            input='secret-pass\n', capture_output=True, text=True,
        )
        if res.returncode != 0:
            raise RuntimeError(f'wprs install failed: {res.stderr}\n{res.stdout}')

    def dump(self, side, dump_script):
        db_cfg = self.source['database']
        if side == 'php':
            user = 'wprs_reference'
            pw = ''
            for line in (native.SITE / 'wp-config.php').read_text().splitlines():
                m = re.match(r"define\('DB_PASSWORD',\s*'([^']*)'\);", line)
                if m:
                    pw = m.group(1)
            db_name = self.ref_db
        else:
            user = db_cfg['user']
            pw = db_cfg['password']
            db_name = self.tgt_db
        res = subprocess.run(
            [str(native.PHP), str(dump_script), db_cfg['host'], str(db_cfg['port']),
             user, pw, db_name, self.prefix, side],
            capture_output=True, text=True, check=True,
        )
        return json.loads(res.stdout)

    def __exit__(self, *_):
        self.tgt_toml.unlink(missing_ok=True)
        if self.site_dir.exists():
            shutil.rmtree(self.site_dir, ignore_errors=True)
        for db in self.created:
            native.sql(f'DROP DATABASE IF EXISTS `{db}`')


def compare_dumps(label, php_dump, wprs_dump, preexisting_user_max_id=1):
    diffs = []

    # 1. Users: compare all columns except `user_pass` (verify wprs imported users have empty user_pass per SPEC §6.19).
    p_users = php_dump['users']
    w_users = wprs_dump['users']
    if len(p_users) != len(w_users):
        diffs.append(f'users count mismatch: php={len(p_users)} wprs={len(w_users)}')
    else:
        for pu, wu in zip(p_users, w_users):
            if int(wu['ID']) > preexisting_user_max_id and wu['user_pass'] != '':
                diffs.append(f"imported user ID={wu['ID']} must have empty user_pass (SPEC §6.19), got {wu['user_pass']!r}")
            pu_cmp = {k: v for k, v in pu.items() if k != 'user_pass'}
            wu_cmp = {k: v for k, v in wu.items() if k != 'user_pass'}
            if pu_cmp != wu_cmp:
                diffs.append(f"user ID={pu['ID']} mismatch:\n  php={pu_cmp}\n  wprs={wu_cmp}")

    # 2. Usermeta (ignore session_tokens / default_password_nag on pre-existing logged-in users; compare all keys for imported users).
    def norm_um(rows):
        out = []
        for r in rows:
            if int(r['user_id']) <= preexisting_user_max_id and r['meta_key'] in ('session_tokens', 'default_password_nag'):
                continue
            out.append(r)
        return out

    pum, wum = norm_um(php_dump['usermeta']), norm_um(wprs_dump['usermeta'])
    if pum != wum:
        if len(pum) != len(wum):
            diffs.append(f'usermeta count mismatch: php={len(pum)} wprs={len(wum)}')
        for i, (a, b) in enumerate(zip(pum, wum)):
            if a != b:
                diffs.append(f'usermeta[{i}] mismatch:\n  php={a}\n  wprs={b}')
                break

    # 3. Terms, term_taxonomy, termmeta, term_relationships.
    for table in ('terms', 'term_taxonomy', 'termmeta', 'term_relationships'):
        if php_dump[table] != wprs_dump[table]:
            # Show first differing row.
            pr, wr = php_dump[table], wprs_dump[table]
            if len(pr) != len(wr):
                diffs.append(f'{table} count mismatch: php={len(pr)} wprs={len(wr)}')
            for i, (a, b) in enumerate(zip(pr, wr)):
                if a != b:
                    diffs.append(f'{table}[{i}] mismatch:\n  php={a}\n  wprs={b}')
                    break

    # 4. Posts (normalize timestamps only on auto-generated nav_menu_item posts, private import uploads, & initial install rows ID=1..3).
    def norm_posts(rows):
        out = []
        for r in rows:
            c = dict(r)
            if int(c['ID']) <= 3 or c['post_type'] == 'nav_menu_item' or (c['post_type'] == 'attachment' and c['post_status'] == 'private'):
                c['post_date'] = '<NOW>'
                c['post_date_gmt'] = '<NOW>'
                if 'post_modified' in c:
                    c['post_modified'] = '<NOW>'
                if 'post_modified_gmt' in c:
                    c['post_modified_gmt'] = '<NOW>'
            out.append(c)
        return out

    pp, wp = norm_posts(php_dump['posts']), norm_posts(wprs_dump['posts'])
    if len(pp) != len(wp):
        diffs.append(f'posts count mismatch: php={len(pp)} wprs={len(wp)}')
        p_ids = {int(r['ID']) for r in pp}
        w_ids = {int(r['ID']) for r in wp}
        diffs.append(f'  only in php IDs: {sorted(p_ids - w_ids)[:15]}')
        diffs.append(f'  only in wprs IDs: {sorted(w_ids - p_ids)[:15]}')
    else:
        for i, (a, b) in enumerate(zip(pp, wp)):
            if a != b:
                bad = {k: (a[k], b[k]) for k in a if a[k] != b[k]}
                diffs.append(f"posts[{i}] (ID={a['ID']} type={a['post_type']} title={a['post_title']!r}) mismatch: {bad}")
                if len(diffs) >= 10:
                    break

    # 5. Postmeta.
    ppm, wpm = php_dump['postmeta'], wprs_dump['postmeta']
    if len(ppm) != len(wpm):
        diffs.append(f'postmeta count mismatch: php={len(ppm)} wprs={len(wpm)}')
        p_keys = [(r['post_id'], r['meta_key']) for r in ppm]
        w_keys = [(r['post_id'], r['meta_key']) for r in wpm]
        diffs.append(f'  only in php: {[x for x in p_keys if x not in w_keys][:10]}')
        diffs.append(f'  only in wprs: {[x for x in w_keys if x not in p_keys][:10]}')
    else:
        for i, (a, b) in enumerate(zip(ppm, wpm)):
            if a != b:
                diffs.append(f'postmeta[{i}] mismatch:\n  php={a}\n  wprs={b}')
                if len(diffs) >= 12:
                    break

    # 6. Comments (ignore initial Hello World comment_date differences for ID=1).
    def norm_comments(rows):
        out = []
        for r in rows:
            c = dict(r)
            if int(c['comment_ID']) == 1:
                c['comment_date'] = '<NOW>'
                c['comment_date_gmt'] = '<NOW>'
            out.append(c)
        return out

    pc, wc = norm_comments(php_dump['comments']), norm_comments(wprs_dump['comments'])
    if len(pc) != len(wc):
        diffs.append(f'comments count mismatch: php={len(pc)} wprs={len(wc)}')
    else:
        for i, (a, b) in enumerate(zip(pc, wc)):
            if a != b:
                bad = {k: (a[k], b[k]) for k in a if a[k] != b[k]}
                diffs.append(f"comments[{i}] (ID={a['comment_ID']}) mismatch: {bad}")
                if len(diffs) >= 14:
                    break

    # 7. Commentmeta & options.
    if php_dump['commentmeta'] != wprs_dump['commentmeta']:
        diffs.append(f'commentmeta mismatch:\n  php={php_dump["commentmeta"][:5]}\n  wprs={wprs_dump["commentmeta"][:5]}')
    if php_dump['options'] != wprs_dump['options']:
        diffs.append(f'options mismatch:\n  php={php_dump["options"]}\n  wprs={wprs_dump["options"]}')

    if diffs:
        raise AssertionError(f'[{label}] PHP vs wprs DB mismatch:\n' + '\n'.join(diffs))


def run_differential_case(label, wxr_path, authors_spec, binary, config_path, importer_dir, run_script, dump_script, repeat=1):
    with ProbeEnv(binary, config_path, importer_dir) as env:
        wprs_out = None
        for _ in range(repeat):
            # Run PHP WP_Import.
            php_res = subprocess.run(
                [str(native.PHP), str(run_script), str(env.site_dir), str(importer_dir),
                 str(wxr_path), json.dumps(authors_spec), '1'],
                capture_output=True, text=True,
            )
            if php_res.returncode != 0:
                raise RuntimeError(f'[{label}] PHP import failed: {php_res.stderr}\n{php_res.stdout}')

            # Run wprs import.
            mode = authors_spec['mode']
            if mode == 'map':
                authors_arg = 'map:' + json.dumps(authors_spec['entries'])
            else:
                authors_arg = mode
            wprs_res = subprocess.run(
                [str(binary), 'import', '--config', str(env.tgt_toml),
                 '--user', '1', '--authors', authors_arg, str(wxr_path)],
                capture_output=True, text=True,
            )
            if wprs_res.returncode != 0:
                raise RuntimeError(f'[{label}] wprs import failed: {wprs_res.stderr}\n{wprs_res.stdout}')
            wprs_out = json.loads(wprs_res.stdout)

        php_dump = env.dump('php', dump_script)
        wprs_dump = env.dump('wprs', dump_script)
        compare_dumps(label, php_dump, wprs_dump)
        return wprs_out


def run_attachment_and_roundtrip_case(binary, config_path, importer_dir, tmp_dir, dump_script):
    wxr_path = tmp_dir / 'attachment-meta.xml'
    wxr_path.write_text(ATTACHMENT_META_WXR, encoding='utf-8')
    with ProbeEnv(binary, config_path, importer_dir) as env:
        # 1. --fetch-attachments must explicitly refuse.
        refuse = subprocess.run(
            [str(binary), 'import', '--config', str(env.tgt_toml),
             '--fetch-attachments', str(wxr_path)],
            capture_output=True, text=True,
        )
        assert refuse.returncode != 0, '--fetch-attachments must refuse'
        assert 'remote attachment fetching' in refuse.stderr.lower(), f'unexpected refusal: {refuse.stderr}'

        # 2. --import-attachment-metadata imports attachment post + JSON metadata + remaps _thumbnail_id.
        res = subprocess.run(
            [str(binary), 'import', '--config', str(env.tgt_toml),
             '--import-attachment-metadata', str(wxr_path)],
            capture_output=True, text=True,
        )
        if res.returncode != 0:
            raise RuntimeError(f'attachment metadata import failed: {res.stderr}\n{res.stdout}')
        report = json.loads(res.stdout)

        dump = env.dump('wprs', dump_script)
        att_id = int(report['processed_posts']['1'])
        assert att_id > 1, f'expected colliding attachment ID=1 to get new ID, got {att_id}'
        att_post = next(p for p in dump['posts'] if int(p['ID']) == att_id)
        assert att_post['post_type'] == 'attachment'
        assert att_post['post_mime_type'] == 'image/jpeg'
        assert int(att_post['post_parent']) == 500, f"expected backfilled post_parent=500, got {att_post['post_parent']}"

        att_meta = {m['meta_key']: m['meta_value'] for m in dump['postmeta'] if int(m['post_id']) == att_id}
        assert att_meta['_wp_attached_file'] == '2026/05/hero.jpg'
        assert att_meta['_wp_attachment_metadata']['width'] == 1200
        assert att_meta['_wp_attachment_metadata']['sizes']['thumbnail']['mime-type'] == 'image/jpeg'

        post_meta = {m['meta_key']: m['meta_value'] for m in dump['postmeta'] if int(m['post_id']) == 500}
        assert str(post_meta['_thumbnail_id']) == str(att_id), (
            f'expected _thumbnail_id remapped to {att_id}, got {post_meta["_thumbnail_id"]}'
        )

        # 3. Round-trip export via wprs HTTP wp-admin/export.php?download=true&content=all.
        with socket.socket() as s:
            s.bind(('127.0.0.1', 0))
            port = s.getsockname()[1]
        log_path = tmp_dir / 'roundtrip-wprs.log'
        with log_path.open('w') as log:
            proc = subprocess.Popen(
                [str(binary), 'serve', '--config', str(env.tgt_toml),
                 '--listen', f'127.0.0.1:{port}', '--root', str(native.SITE)],
                cwd=ROOT, stdout=log, stderr=log,
            )
        try:
            for _ in range(100):
                if proc.poll() is not None:
                    raise RuntimeError(f'wprs serve exited early: {log_path.read_text()}')
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=0.2):
                        break
                except OSError:
                    time.sleep(0.05)

            # Log in as admin to download export.
            conn = http.client.HTTPConnection('127.0.0.1', port, timeout=30)
            body = 'log=admin&pwd=secret-pass&wp-submit=Log+In&testcookie=1'
            conn.request('POST', '/wp-login.php', body=body, headers={
                'Host': 'wxr.example.test',
                'Content-Type': 'application/x-www-form-urlencoded',
                'Cookie': 'wordpress_test_cookie=WP%20Cookie%20check',
            })
            login_resp = conn.getresponse()
            login_resp.read()
            cookies = []
            for k, v in login_resp.getheaders():
                if k.lower() == 'set-cookie':
                    cookies.append(v.split(';', 1)[0])
            cookie_hdr = '; '.join(cookies)

            conn.request('GET', '/wp-admin/export.php?download=true&content=all', headers={
                'Host': 'wxr.example.test',
                'Cookie': cookie_hdr,
            })
            exp_resp = conn.getresponse()
            exported_xml = exp_resp.read()
            assert exp_resp.status == 200, f'export failed with {exp_resp.status}'
            conn.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)

        # Parse the re-exported WXR via `wprs vectors wxr-parse` and verify round-trip fidelity!
        parse_res = subprocess.run(
            [str(binary), 'vectors', 'wxr-parse'],
            input=json.dumps({'xml': exported_xml.decode('utf-8')}) + '\n',
            capture_output=True, text=True, check=True,
        )
        parsed = json.loads(parse_res.stdout.strip())
        assert parsed['ok'], f're-exported WXR failed to parse: {parsed}'
        titles = {p['post_title']: p for p in parsed['data']['posts']}
        assert 'Hero Banner' in titles and 'Post With Featured Image' in titles
        hero = titles['Hero Banner']
        hero_meta = {m['key']: m['value'] for m in hero['postmeta']}
        assert hero_meta['_wp_attached_file'] == '2026/05/hero.jpg'
        # Verify `_wp_attachment_metadata` was re-serialized back to PHP format on export!
        assert hero_meta['_wp_attachment_metadata'].startswith('a:4:{'), (
            f'expected PHP-serialized attachment metadata on export, got {hero_meta["_wp_attachment_metadata"]!r}'
        )
        featured = titles['Post With Featured Image']
        featured_meta = {m['key']: m['value'] for m in featured['postmeta']}
        assert featured_meta['_thumbnail_id'] == str(att_id)


def _free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def _wait_tcp(port, proc, log_path):
    for _ in range(120):
        if proc.poll() is not None:
            raise RuntimeError(f'server exited early:\n{log_path.read_text()}')
        try:
            with socket.create_connection(('127.0.0.1', port), timeout=0.2):
                return
        except OSError:
            time.sleep(0.05)
    raise RuntimeError(f'server did not listen on {port}:\n{log_path.read_text()}')


def _http_req(port, method, path, body=None, headers=None):
    conn = http.client.HTTPConnection('127.0.0.1', port, timeout=30)
    hdrs = {'Host': 'wxr.example.test'}
    if headers:
        hdrs.update(headers)
    conn.request(method, path, body=body, headers=hdrs)
    resp = conn.getresponse()
    data = resp.read()
    resp_hdrs = {k.lower(): v for k, v in resp.getheaders()}
    set_cookies = [v.split(';', 1)[0] for k, v in resp.getheaders() if k.lower() == 'set-cookie']
    conn.close()
    return resp.status, resp_hdrs, set_cookies, data


def _login(port, user, password):
    body = urllib.parse.urlencode({
        'log': user,
        'pwd': password,
        'wp-submit': 'Log In',
        'testcookie': '1',
    })
    status, _, cookies, _ = _http_req(
        port, 'POST', '/wp-login.php', body=body,
        headers={
            'Content-Type': 'application/x-www-form-urlencoded',
            'Cookie': 'wordpress_test_cookie=WP%20Cookie%20check',
        },
    )
    assert status == 302 and cookies, f'login failed for {user} on port {port}: status={status} cookies={cookies}'
    return '; '.join(cookies)


def _multipart_body(fields, file_field=None):
    boundary = '----WprsWxrBoundary9a8b7c6d'
    parts = []
    for k, v in fields:
        parts.append(
            f'--{boundary}\r\n'
            f'Content-Disposition: form-data; name="{k}"\r\n\r\n'
            f'{v}\r\n'.encode('utf-8')
        )
    if file_field is not None:
        field_name, filename, content_type, data = file_field
        parts.append(
            f'--{boundary}\r\n'
            f'Content-Disposition: form-data; name="{field_name}"; filename="{filename}"\r\n'
            f'Content-Type: {content_type}\r\n\r\n'.encode('utf-8')
            + data
            + b'\r\n'
        )
    parts.append(f'--{boundary}--\r\n'.encode('utf-8'))
    return b''.join(parts), f'multipart/form-data; boundary={boundary}'


def _norm_admin_html(raw_bytes):
    text = raw_bytes.decode('utf-8', errors='replace')
    # Normalize session-specific nonces and upload/time stamps.
    text = re.sub(r'(_wpnonce(?:&#038;|&amp;|&|=)?(?:value=")?)[0-9a-f]{10}', r'\1<NONCE>', text)
    text = re.sub(r'(name="_wpnonce" value=")[0-9a-f]{10}"', r'\1<NONCE>"', text)
    text = re.sub(r'(_wpnonce=)[0-9a-f]{10}', r'\1<NONCE>', text)
    text = re.sub(r'("nonce":")[0-9a-f]{10}"', r'\1<NONCE>"', text)
    text = re.sub(r'(logout&#038;_wpnonce=)[0-9a-f]{10}', r'\1<NONCE>', text)
    text = re.sub(r'(createNonceMiddleware\(\s*"?)[0-9a-f]{10}', r'\1<NONCE>', text)
    text = re.sub(r'(compressionNonce = ")[0-9a-f]{10}"', r'\1<NONCE>"', text)
    text = re.sub(r'("time":)"?\d+"?', r'\1"<TIME>"', text)
    text = re.sub(r'(name="import_id" value=")\d+"', r'\1<IMPORT_ID>"', text)
    # Normalize minor PHP vs wprs whitespace inside footer/version if needed (keep strict first!).
    return text


def _assert_html_equal(label, php_bytes, wprs_bytes):
    a = _norm_admin_html(php_bytes)
    b = _norm_admin_html(wprs_bytes)
    # Use the official strict DOM comparator (`compare.html_body`).
    ha = compare.html_body(a)
    hb = compare.html_body(b)
    if ha != hb:
        sa = json.dumps(ha, indent=1, ensure_ascii=False)
        sb = json.dumps(hb, indent=1, ensure_ascii=False)
        diff = ''.join(difflib.unified_diff(
            sa.splitlines(keepends=True),
            sb.splitlines(keepends=True),
            fromfile=f'{label}:php',
            tofile=f'{label}:wprs',
            n=3,
        ))
        raise AssertionError(f'[{label}] HTML DOM mismatch:\n{diff[:4000]}')


def run_admin_importer_screens_case(binary, config_path, importer_dir, tmp_dir, dump_script):
    """Differential HTTP + DB state suite for Tools > Import WordPress admin
    screens (`wp-admin/admin.php?import=wordpress` steps 0, 1, 2)."""
    with ProbeEnv(binary, config_path, importer_dir) as env:
        # Install wordpress-importer plugin into the PHP reference probe site and activate it in PHP DB ONLY.
        php_plugin_dir = env.site_dir / 'wp-content' / 'plugins' / 'wordpress-importer'
        shutil.copytree(importer_dir, php_plugin_dir)

        # Separate root directory for wprs so uploaded `.xml.txt` files never collide on disk.
        wprs_root = tmp_dir / 'wprs-admin-root'
        if wprs_root.exists():
            shutil.rmtree(wprs_root)
        shutil.copytree(env.site_dir, wprs_root, ignore=shutil.ignore_patterns('wordpress-importer'))

        # Activate wordpress-importer on PHP and create an identical 'editor' user on both PHP and wprs DBs.
        php_setup = r'''<?php
$_SERVER['HTTP_HOST'] = 'wxr.example.test';
$_SERVER['REQUEST_URI'] = '/wp-admin/';
$_SERVER['SERVER_PROTOCOL'] = 'HTTP/1.1';
require $argv[1] . '/wp-load.php';
update_option('active_plugins', array('wordpress-importer/wordpress-importer.php'));
wp_insert_user(array(
    'user_login' => 'editor_user',
    'user_pass' => 'editor-pass',
    'user_email' => 'editor@example.test',
    'display_name' => 'Editor User',
    'role' => 'editor',
));
'''
        res = subprocess.run([str(native.PHP), '-r', php_setup[5:], str(env.site_dir)],
                             capture_output=True, text=True)
        if res.returncode != 0:
            raise RuntimeError(f'PHP admin setup failed: {res.stderr}\n{res.stdout}')

        # Mirror the same editor user into wprs DB via a temporary PHP script with wprs DB? No — use wprs HTTP or SQL!
        # Even simpler: copy the editor user row + usermeta directly from PHP DB to wprs DB so user IDs & hashes match.
        native.sql(
            f"INSERT INTO `{env.tgt_db}`.wp_users SELECT * FROM `{env.ref_db}`.wp_users WHERE user_login = 'editor_user'"
        )
        # Convert PHP-serialized capabilities to JSON for wprs!
        native.sql(
            f"INSERT INTO `{env.tgt_db}`.wp_usermeta (user_id, meta_key, meta_value) "
            f"SELECT user_id, meta_key, CASE WHEN meta_key = 'wp_capabilities' "
            f"THEN '{{\"editor\":true}}' ELSE meta_value END "
            f"FROM `{env.ref_db}`.wp_usermeta WHERE user_id = 2"
        )

        # Start PHP built-in server and wprs server side-by-side.
        php_port = _free_port()
        wprs_port = _free_port()
        php_log = tmp_dir / 'admin-php.log'
        wprs_log = tmp_dir / 'admin-wprs.log'
        php_ini_args = [
            '-d', 'upload_max_filesize=2M',
            '-d', 'post_max_size=8M',
            '-d', 'display_errors=0',
        ]
        with php_log.open('w') as plog, wprs_log.open('w') as wlog:
            php_proc = subprocess.Popen(
                [str(native.PHP), *php_ini_args, '-S', f'127.0.0.1:{php_port}', '-t', str(env.site_dir)],
                cwd=env.site_dir, stdout=plog, stderr=plog,
            )
            wprs_proc = subprocess.Popen(
                [str(binary), 'serve', '--config', str(env.tgt_toml),
                 '--listen', f'127.0.0.1:{wprs_port}', '--root', str(wprs_root)],
                cwd=ROOT, stdout=wlog, stderr=wlog,
            )
        try:
            _wait_tcp(php_port, php_proc, php_log)
            _wait_tcp(wprs_port, wprs_proc, wprs_log)

            php_admin = _login(php_port, 'admin', 'secret-pass')
            wprs_admin = _login(wprs_port, 'admin', 'secret-pass')
            php_editor = _login(php_port, 'editor_user', 'editor-pass')
            wprs_editor = _login(wprs_port, 'editor_user', 'editor-pass')

            # 1. Capability check: editor lacks `import` cap -> 500 wp_die matching PHP.
            ps, _, _, pb = _http_req(php_port, 'GET', '/wp-admin/admin.php?import=wordpress',
                                     headers={'Cookie': php_editor})
            ws, _, _, wb = _http_req(wprs_port, 'GET', '/wp-admin/admin.php?import=wordpress',
                                     headers={'Cookie': wprs_editor})
            assert ps == ws == 500, f'editor cap status mismatch: php={ps} wprs={ws}'
            _assert_html_equal('admin-import-editor-die', pb, wb)

            # 2. Unknown / traversal importer -> 302 redirect to import.php?invalid=...
            for slug in ('rss', '../etc/passwd'):
                q = urllib.parse.urlencode({'import': slug})
                ps, ph, _, _ = _http_req(php_port, 'GET', f'/wp-admin/admin.php?{q}',
                                         headers={'Cookie': php_admin})
                ws, wh, _, _ = _http_req(wprs_port, 'GET', f'/wp-admin/admin.php?{q}',
                                         headers={'Cookie': wprs_admin})
                assert ps == ws == 302, f'invalid importer {slug} status: php={ps} wprs={ws}'
                assert ph.get('location') == wh.get('location'), (
                    f'invalid importer {slug} Location mismatch: php={ph.get("location")!r} wprs={wh.get("location")!r}'
                )

            # 3. Step 0 (greet): GET /wp-admin/admin.php?import=wordpress
            ps, _, _, pb0 = _http_req(php_port, 'GET', '/wp-admin/admin.php?import=wordpress',
                                      headers={'Cookie': php_admin})
            ws, _, _, wb0 = _http_req(wprs_port, 'GET', '/wp-admin/admin.php?import=wordpress',
                                      headers={'Cookie': wprs_admin})
            assert ps == ws == 200, f'step 0 status: php={ps} wprs={ws}'
            _assert_html_equal('admin-import-step0', pb0, wb0)

            # Extract step 1 upload action URLs (with valid nonces) from step 0 HTML.
            def extract_action(html_bytes):
                m = re.search(r'id="import-upload-form"[^>]*action="([^"]+)"', html_bytes.decode())
                assert m, 'missing import-upload-form action'
                return m.group(1).replace('&#038;', '&').replace('&amp;', '&')

            php_step1_url = '/wp-admin/' + extract_action(pb0)
            wprs_step1_url = '/wp-admin/' + extract_action(wb0)

            # 4. Step 1 error cases: missing file field, empty filename, invalid XML.
            for err_label, file_spec in [
                ('step1-no-file-field', None),
                ('step1-empty-filename', ('import', '', 'application/octet-stream', b'')),
                ('step1-invalid-xml', ('import', 'bad.xml', 'text/xml', b'<not-wxr/>')),
            ]:
                mp_body, mp_ct = _multipart_body([('action', 'save')], file_spec)
                ps, _, _, pb = _http_req(php_port, 'POST', php_step1_url, body=mp_body,
                                         headers={'Cookie': php_admin, 'Content-Type': mp_ct})
                ws, _, _, wb = _http_req(wprs_port, 'POST', wprs_step1_url, body=mp_body,
                                         headers={'Cookie': wprs_admin, 'Content-Type': mp_ct})
                assert ps == ws == 200, f'{err_label} status: php={ps} wprs={ws}'
                _assert_html_equal(err_label, pb, wb)

            # 5. Step 1 valid upload of RICH_WXR_12 -> author mapping form parity!
            mp_body, mp_ct = _multipart_body(
                [('action', 'save'), ('max_file_size', '2097152')],
                ('import', 'rich-export.xml', 'text/xml', RICH_WXR_12.encode('utf-8')),
            )
            ps, _, _, pb1 = _http_req(php_port, 'POST', php_step1_url, body=mp_body,
                                      headers={'Cookie': php_admin, 'Content-Type': mp_ct})
            ws, _, _, wb1 = _http_req(wprs_port, 'POST', wprs_step1_url, body=mp_body,
                                      headers={'Cookie': wprs_admin, 'Content-Type': mp_ct})
            assert ps == ws == 200, f'step 1 upload status: php={ps} wprs={ws}'
            _assert_html_equal('admin-import-step1-rich', pb1, wb1)

            def extract_step2_fields(html_bytes):
                s = html_bytes.decode()
                m_nonce = re.search(r'id="_wpnonce" name="_wpnonce" value="([0-9a-f]+)"', s)
                m_id = re.search(r'name="import_id" value="(\d+)"', s)
                assert m_nonce and m_id, f'missing step2 nonce/import_id in {s[:600]}'
                return m_nonce.group(1), int(m_id.group(1))

            php_nonce2, php_import_id = extract_step2_fields(pb1)
            wprs_nonce2, wprs_import_id = extract_step2_fields(wb1)

            # Verify uploaded `.xml.txt` file exists on disk in wprs uploads before step 2!
            wprs_uploads = list((wprs_root / 'wp-content' / 'uploads').rglob('rich-export*.txt'))
            assert len(wprs_uploads) == 1, f'expected 1 uploaded WXR file, found {wprs_uploads}'
            uploaded_file_path = wprs_uploads[0]

            # 6. Explicit 501 refusals on wprs step 2: fetch_attachments=1 and rewrite_urls=1.
            for refuse_label, extra in [
                ('step2-refuse-fetch-attachments', {'fetch_attachments': '1', 'rewrite_urls': '0'}),
                ('step2-refuse-rewrite-urls', {'rewrite_urls': '1'}),
            ]:
                form = urllib.parse.urlencode({
                    '_wpnonce': wprs_nonce2,
                    'import_id': str(wprs_import_id),
                    **extra,
                })
                ws, _, _, _ = _http_req(wprs_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                                        body=form, headers={
                                            'Cookie': wprs_admin,
                                            'Content-Type': 'application/x-www-form-urlencoded',
                                        })
                assert ws == 501, f'{refuse_label}: expected 501, got {ws}'

            # 7. Step 2 missing import_id -> exact "file does not exist" error matching PHP!
            for port, cookie, nonce2, out_list in [
                (php_port, php_admin, php_nonce2, []),
            ]:
                pass
            ps, _, _, pb_miss = _http_req(
                php_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=urllib.parse.urlencode({'_wpnonce': php_nonce2, 'import_id': '999999', 'rewrite_urls': '0'}),
                headers={'Cookie': php_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            ws, _, _, wb_miss = _http_req(
                wprs_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=urllib.parse.urlencode({'_wpnonce': wprs_nonce2, 'import_id': '999999', 'rewrite_urls': '0'}),
                headers={'Cookie': wprs_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            assert ps == ws == 200, f'step2-missing status: php={ps} wprs={ws}'
            _assert_html_equal('admin-import-step2-missing', pb_miss, wb_miss)

            # 8. Step 2 full import with mixed author mappings!
            def step2_form(nonce2, import_id):
                return urllib.parse.urlencode([
                    ('_wpnonce', nonce2),
                    ('import_id', str(import_id)),
                    ('imported_authors[0]', 'alice'),
                    ('user_map[0]', '0'),
                    ('user_new[0]', ''),
                    ('imported_authors[1]', 'bob'),
                    ('user_map[1]', '1'),
                    ('user_new[1]', ''),
                    ('imported_authors[2]', 'carol'),
                    ('user_map[2]', '0'),
                    ('user_new[2]', 'carol_new'),
                    ('imported_authors[3]', 'admin'),
                    ('user_map[3]', '0'),
                    ('user_new[3]', ''),
                    ('rewrite_urls', '0'),
                ])

            ps, _, _, pb2 = _http_req(
                php_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=step2_form(php_nonce2, php_import_id),
                headers={'Cookie': php_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            ws, _, _, wb2 = _http_req(
                wprs_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=step2_form(wprs_nonce2, wprs_import_id),
                headers={'Cookie': wprs_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            assert ps == ws == 200, f'step 2 import status: php={ps} wprs={ws}'
            _assert_html_equal('admin-import-step2-rich', pb2, wb2)

            # Verify temporary WXR upload file was deleted by wp_import_cleanup()!
            assert not uploaded_file_path.exists(), f'uploaded WXR file was not cleaned up: {uploaded_file_path}'

            # Compare every database table row-by-row between PHP and wprs after full web UI import!
            php_dump = env.dump('php', dump_script)
            wprs_dump = env.dump('wprs', dump_script)
            compare_dumps('admin-ui-rich-1.2', php_dump, wprs_dump, preexisting_user_max_id=2)

            # 9. Re-import same WXR through web UI -> verify duplicate notices HTML parity!
            ps, _, _, pb1_dup = _http_req(php_port, 'POST', php_step1_url, body=mp_body,
                                          headers={'Cookie': php_admin, 'Content-Type': mp_ct})
            ws, _, _, wb1_dup = _http_req(wprs_port, 'POST', wprs_step1_url, body=mp_body,
                                          headers={'Cookie': wprs_admin, 'Content-Type': mp_ct})
            pn2_dup, pid_dup = extract_step2_fields(pb1_dup)
            wn2_dup, wid_dup = extract_step2_fields(wb1_dup)
            ps, _, _, pb2_dup = _http_req(
                php_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=urllib.parse.urlencode({'_wpnonce': pn2_dup, 'import_id': str(pid_dup), 'rewrite_urls': '0'}),
                headers={'Cookie': php_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            ws, _, _, wb2_dup = _http_req(
                wprs_port, 'POST', '/wp-admin/admin.php?import=wordpress&step=2',
                body=urllib.parse.urlencode({'_wpnonce': wn2_dup, 'import_id': str(wid_dup), 'rewrite_urls': '0'}),
                headers={'Cookie': wprs_admin, 'Content-Type': 'application/x-www-form-urlencoded'},
            )
            assert ps == ws == 200
            _assert_html_equal('admin-import-step2-reimport-notices', pb2_dup, wb2_dup)

            # 10. WXR 1.0 upload step 1 -> verify legacy 1.0 author form HTML parity!
            mp10_body, mp10_ct = _multipart_body(
                [('action', 'save')],
                ('import', 'legacy-1.0.xml', 'text/xml', WXR_10.encode('utf-8')),
            )
            ps, _, _, pb1_10 = _http_req(php_port, 'POST', php_step1_url, body=mp10_body,
                                         headers={'Cookie': php_admin, 'Content-Type': mp10_ct})
            ws, _, _, wb1_10 = _http_req(wprs_port, 'POST', wprs_step1_url, body=mp10_body,
                                         headers={'Cookie': wprs_admin, 'Content-Type': mp10_ct})
            assert ps == ws == 200
            _assert_html_equal('admin-import-step1-wxr10', pb1_10, wb1_10)
        finally:
            php_proc.terminate()
            wprs_proc.terminate()
            php_proc.wait(timeout=10)
            wprs_proc.wait(timeout=10)
            shutil.rmtree(wprs_root, ignore_errors=True)


def main():
    binary = ROOT / 'target/debug/wprs'
    if not binary.exists():
        raise SystemExit(f'missing binary {binary}; build wprs first')
    config_path = runner.LOCAL / 'wprs.toml'
    if not config_path.exists():
        raise SystemExit(f'missing {config_path}; initialise harness instance first')

    with tempfile.TemporaryDirectory(prefix='wprs-wxr-import-') as tmp:
        tmp_dir = Path(tmp)
        importer_root = tmp_dir / 'importer'
        with zipfile.ZipFile(IMPORTER_ZIP) as zf:
            zf.extractall(importer_root)
        importer_dir = importer_root / 'wordpress-importer'
        run_script = tmp_dir / 'run_import.php'
        run_script.write_text(PHP_RUN_IMPORT, encoding='utf-8')
        dump_script = tmp_dir / 'dump_db.php'
        dump_script.write_text(PHP_DUMP_DB, encoding='utf-8')

        # Case 1: Rich WXR 1.2 with mixed author mappings (create, map, new_login, duplicate fallback).
        rich_path = tmp_dir / 'rich-1.2.xml'
        rich_path.write_text(RICH_WXR_12, encoding='utf-8')
        rich_authors = {
            'mode': 'map',
            'entries': [
                {'old_login': 'alice', 'map_user_id': 0, 'new_user_login': ''},
                {'old_login': 'bob', 'map_user_id': 1, 'new_user_login': ''},
                {'old_login': 'carol', 'map_user_id': 0, 'new_user_login': 'carol_new'},
                {'old_login': 'admin', 'map_user_id': 0, 'new_user_login': ''},
            ],
        }
        r1 = run_differential_case(
            'rich-1.2-mapped', rich_path, rich_authors,
            binary, config_path, importer_dir, run_script, dump_script,
        )
        print(f"PASS rich-1.2-mapped (posts={len(r1['processed_posts'])}, menu_items={len(r1['processed_menu_items'])}, comments={r1['comments_inserted']}, authors_created={r1['authors_created']})")

        # Case 1b: Re-import dedup (post_exists, comment_exists, term_exists).
        r1b = run_differential_case(
            'rich-1.2-reimport-dedup', rich_path, {'mode': 'skip'},
            binary, config_path, importer_dir, run_script, dump_script, repeat=2,
        )
        assert r1b['comments_inserted'] == 0, f'expected 0 duplicate comments on re-import, got {r1b}'
        print(f"PASS rich-1.2-reimport-dedup (posts={len(r1b['processed_posts'])}, duplicate_comments=0)")

        # Case 2: WXR 1.0 author extraction + domain="tag" -> post_tag.
        wxr10_path = tmp_dir / 'legacy-1.0.xml'
        wxr10_path.write_text(WXR_10, encoding='utf-8')
        r2 = run_differential_case(
            'wxr-1.0-create', wxr10_path, {'mode': 'create'},
            binary, config_path, importer_dir, run_script, dump_script,
        )
        print(f"PASS wxr-1.0-create (posts={len(r2['processed_posts'])})")

        # Case 3: Official 609 KiB themeunittestdata.wordpress.xml!
        r3 = run_differential_case(
            'themeunittestdata', UNIT_WXR, {'mode': 'create'},
            binary, config_path, importer_dir, run_script, dump_script,
        )
        print(f"PASS themeunittestdata (posts={len(r3['processed_posts'])}, terms={len(r3['processed_terms'])}, menu_items={len(r3['processed_menu_items'])}, comments={r3['comments_inserted']}, authors_created={r3['authors_created']})")

        # Case 4: Attachment metadata mode + refusal of --fetch-attachments + round-trip export_wp()!
        run_attachment_and_roundtrip_case(binary, config_path, importer_dir, tmp_dir, dump_script)
        print('PASS attachment-metadata + fetch-attachments refusal + round-trip export_wp()')

        # Case 5: Tools > Import WordPress admin screens (steps 0/1/2 HTTP + DB differential)!
        run_admin_importer_screens_case(binary, config_path, importer_dir, tmp_dir, dump_script)
        print('PASS admin-importer-screens (steps 0/1/2, errors, redirects, author mapping, cleanup, DB parity)')

    print('ALL WXR IMPORT CHECKS PASSED')


if __name__ == '__main__':
    main()
