<?php
// Harness only. Unit-content fixture family (SPEC.md §11.1), loaded by WP-CLI into
// this instance's disposable reference site after the official theme unit test
// data. Every date is fixed, so the content does not depend on when it is built.
if (get_option('wprs_unit_fixture') === '2') { echo "unit fixture already present\n"; return; }
if (get_option('wprs_unit_fixture') !== false) { throw new RuntimeException('Unit fixture version changed; recreate this instance'); }
update_option('wprs_db_version', '1', false);
kses_remove_filters();
$ok = static function ($value) {
    if (is_wp_error($value)) { throw new RuntimeException($value->get_error_message()); }
    return $value;
};
update_option('blogname', 'WordPress Rust unit fixture');
update_option('blogdescription', 'Content for differential tests & “edge” cases');
update_option('posts_per_page', 5);
update_option('posts_per_rss', 7);
update_option('comments_per_page', 5);
update_option('page_comments', 1);
update_option('thread_comments', 1);
update_option('thread_comments_depth', 4);
update_option('default_comments_page', 'newest');
update_option('comment_order', 'asc');
update_option('timezone_string', 'UTC');

// Users of every role, plus names that need escaping and a user without posts.
$users = [];
foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $index => $role) {
    $users[$role] = $ok(wp_insert_user(['user_login' => "unit_$role", 'user_pass' => wp_generate_password(32),
        'user_email' => "unit_$role@example.test", 'role' => $role, 'display_name' => 'Unit ' . ucfirst($role),
        'user_registered' => sprintf('2019-0%d-01 00:00:00', $index + 1), 'description' => "Biography of the $role."]));
}
$users['special'] = $ok(wp_insert_user(['user_login' => 'unit_special', 'user_pass' => wp_generate_password(32),
    'user_email' => 'unit_special@example.test', 'role' => 'author', 'display_name' => 'Zoë O’Brien <b>&</b> "Co"',
    'user_nicename' => 'zoe-obrien', 'user_url' => 'http://example.test/zoë', 'user_registered' => '2019-06-01 00:00:00']));
$users['idle'] = $ok(wp_insert_user(['user_login' => 'unit_idle', 'user_pass' => wp_generate_password(32),
    'user_email' => 'unit_idle@example.test', 'role' => 'author', 'user_registered' => '2019-07-01 00:00:00']));

// Taxonomy: a three-level hierarchy, an empty term and names that need escaping.
$term = static fn(string $name, string $taxonomy, array $args = []) => (int) $ok(wp_insert_term($name, $taxonomy, $args))['term_id'];
$cat = ['parent' => $term('Unit parent', 'category', ['slug' => 'unit-parent', 'description' => 'Top <em>level</em> category.'])];
$cat['child'] = $term('Unit child', 'category', ['slug' => 'unit-child', 'parent' => $cat['parent']]);
$cat['grandchild'] = $term('Unit grandchild', 'category', ['slug' => 'unit-grandchild', 'parent' => $cat['child']]);
$cat['empty'] = $term('Unit empty', 'category', ['slug' => 'unit-empty']);
$cat['special'] = $term('Ünïcode & "quotes" <tag>', 'category', ['slug' => 'unit-special']);
$cat['many'] = $term('Unit many posts', 'category', ['slug' => 'unit-many']);
$tags = [];
foreach (['alpha', 'beta', 'gamma', 'delta', 'epsilon', 'zeta', 'eta', 'theta', 'iota', 'kappa', 'lambda', 'c++ & c#'] as $name) {
    $tags[] = $term('Unit ' . $name, 'post_tag');
}

// Media of several types, written under a fixed upload month.
$attachments = [];
$upload = static function (string $name, string $bytes, string $mime, int $parent = 0) use ($ok, $users) {
    $file = wp_upload_bits($name, null, $bytes, '2020/02');
    if ($file['error']) { throw new RuntimeException($file['error']); }
    $id = $ok(wp_insert_attachment(['post_title' => "Unit media $name", 'post_mime_type' => $mime, 'post_status' => 'inherit',
        'post_author' => $users['author'], 'post_date' => '2020-02-02 10:00:00', 'post_date_gmt' => '2020-02-02 10:00:00',
        'post_excerpt' => "Caption for $name", 'post_content' => "Description of $name"], $file['file'], $parent, true));
    require_once ABSPATH . 'wp-admin/includes/image.php';
    wp_update_attachment_metadata($id, wp_generate_attachment_metadata($id, $file['file']));
    update_post_meta($id, '_wp_attachment_image_alt', "Alternative text for $name");
    return $id;
};
$image = static function (int $width, int $height, string $format): string {
    $canvas = imagecreatetruecolor($width, $height);
    for ($i = 0; $i < 8; $i++) {
        imagefilledrectangle($canvas, intdiv($i * $width, 8), 0, intdiv(($i + 1) * $width, 8), $height,
            imagecolorallocate($canvas, 30 * $i, 255 - 30 * $i, 120));
    }
    ob_start();
    $format === 'png' ? imagepng($canvas) : ($format === 'gif' ? imagegif($canvas) : imagejpeg($canvas, null, 80));
    return ob_get_clean();
};
$attachments['landscape'] = $upload('unit-landscape.jpg', $image(3000, 1600, 'jpeg'), 'image/jpeg');
$attachments['portrait'] = $upload('unit-portrait.png', $image(600, 1400, 'png'), 'image/png');
$attachments['small'] = $upload('unit-small.gif', $image(64, 64, 'gif'), 'image/gif');
$attachments['text'] = $upload('unit-notes.txt', "Plain text attachment.\n", 'text/plain');
$attachments['pdf'] = $upload('unit-document.pdf', "%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n", 'application/pdf');

$block = static fn(string $markup): string => trim($markup);
$post = static function (array $data) use ($ok, $users) {
    $data += ['post_type' => 'post', 'post_status' => 'publish', 'post_author' => $users['author'],
              'comment_status' => 'open', 'ping_status' => 'closed'];
    $data['post_date_gmt'] = $data['post_date'];
    return $ok(wp_insert_post($data, true));
};
$ids = [];
$simple = '<!-- wp:paragraph --><p>Unit fixture paragraph with <strong>bold</strong>, <em>emphasis</em> and a <a href="http://127.0.0.1:8081/?p=1">link</a>.</p><!-- /wp:paragraph -->';
// Statuses, visibility, titles and excerpts.
$ids['published'] = $post(['post_title' => 'Unit published post', 'post_name' => 'unit-published', 'post_content' => $simple, 'post_date' => '2020-01-15 09:30:00']);
$ids['sticky-a'] = $post(['post_title' => 'Unit sticky post A', 'post_name' => 'unit-sticky-a', 'post_content' => $simple, 'post_date' => '2019-03-10 08:00:00']);
$ids['sticky-b'] = $post(['post_title' => 'Unit sticky post B', 'post_name' => 'unit-sticky-b', 'post_content' => $simple, 'post_date' => '2019-03-11 08:00:00']);
stick_post($ids['sticky-a']);
stick_post($ids['sticky-b']);
foreach (['private', 'draft', 'pending', 'future', 'trash'] as $status) {
    $ids[$status] = $post(['post_title' => "Unit $status post", 'post_name' => "unit-$status", 'post_content' => $simple, 'post_status' => $status,
        'post_date' => $status === 'future' ? '2099-01-01 12:00:00' : '2020-03-01 12:00:00']);
}
$ids['password'] = $post(['post_title' => 'Unit password post', 'post_name' => 'unit-password', 'post_content' => $simple, 'post_password' => 'unit-secret', 'post_date' => '2020-03-02 12:00:00']);
$ids['no-title'] = $post(['post_title' => '', 'post_name' => 'unit-no-title', 'post_content' => $simple, 'post_date' => '2020-03-03 12:00:00']);
$ids['no-content'] = $post(['post_title' => 'Unit post without content', 'post_name' => 'unit-no-content', 'post_content' => '', 'post_date' => '2020-03-04 12:00:00']);
$ids['special-title'] = $post(['post_title' => 'Unit <em>markup</em> & "quotes" — it’s 5 > 3 ©', 'post_name' => 'unit-special-title', 'post_content' => $simple, 'post_date' => '2020-03-05 12:00:00']);
$ids['long-title'] = $post(['post_title' => 'Unit ' . str_repeat('very long title ', 20), 'post_name' => 'unit-long-title', 'post_content' => $simple, 'post_date' => '2020-03-06 12:00:00']);
$ids['excerpt'] = $post(['post_title' => 'Unit manual excerpt', 'post_name' => 'unit-excerpt', 'post_content' => $simple, 'post_excerpt' => 'A hand-written <b>excerpt</b> & more.', 'post_date' => '2020-03-07 12:00:00']);
$ids['more'] = $post(['post_title' => 'Unit more tag', 'post_name' => 'unit-more', 'post_date' => '2020-03-08 12:00:00',
    'post_content' => "<!-- wp:paragraph --><p>Before the more tag.</p><!-- /wp:paragraph -->\n<!-- wp:more --><!--more--><!-- /wp:more -->\n<!-- wp:paragraph --><p>After the more tag.</p><!-- /wp:paragraph -->"]);
$ids['paged'] = $post(['post_title' => 'Unit paged post', 'post_name' => 'unit-paged', 'post_date' => '2020-03-09 12:00:00',
    'post_content' => "<!-- wp:paragraph --><p>Page one.</p><!-- /wp:paragraph -->\n<!-- wp:nextpage --><!--nextpage--><!-- /wp:nextpage -->\n<!-- wp:paragraph --><p>Page two.</p><!-- /wp:paragraph -->\n<!-- wp:nextpage --><!--nextpage--><!-- /wp:nextpage -->\n<!-- wp:paragraph --><p>Page three.</p><!-- /wp:paragraph -->"]);
$ids['closed'] = $post(['post_title' => 'Unit comments closed', 'post_name' => 'unit-closed', 'post_content' => $simple, 'comment_status' => 'closed', 'post_date' => '2020-03-10 12:00:00']);
$ids['long'] = $post(['post_title' => 'Unit long text', 'post_name' => 'unit-long', 'post_date' => '2020-03-11 12:00:00',
    'post_content' => implode("\n", array_map(static fn($i) => "<!-- wp:paragraph --><p>Paragraph $i. " . str_repeat('Lorem ipsum dolor sit amet, consectetur adipiscing elit. ', 6) . '</p><!-- /wp:paragraph -->', range(1, 30)))]);
// Classic (non-block) content: autop, texturize, shortcodes and entities.
$ids['classic'] = $post(['post_title' => 'Unit classic content', 'post_name' => 'unit-classic', 'post_date' => '2018-11-05 07:00:00',
    'post_content' => "First line of \"classic\" text -- with dashes... and (c) 2x3.\nSecond line.\n\n<h2>Heading</h2>\n<ul>\n<li>One</li>\n<li>Two</li>\n</ul>\n\n[caption id=\"attachment_{$attachments['small']}\" align=\"alignleft\" width=\"64\"]<img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-small.gif\" alt=\"\" width=\"64\" height=\"64\" class=\"size-full wp-image-{$attachments['small']}\" /> A caption[/caption]\n\n[gallery ids=\"{$attachments['landscape']},{$attachments['portrait']}\" columns=\"2\"]\n\n[unknown_shortcode attr=\"1\"]left as written[/unknown_shortcode]\n\n<pre>  preformatted\n   text </pre>\n\nhttp://example.test/a-plain-link and wordpress :) &amp; &lt;b&gt; &#8212; &nbsp;"]);
// Dates: several years, months and days, some sharing a day; several authors.
$n = 0;
foreach (['2017-12-31 23:59:59', '2018-01-01 00:00:00', '2018-01-01 12:00:00', '2018-06-15 10:00:00', '2019-02-28 10:00:00',
          '2020-02-29 10:00:00', '2021-07-04 10:00:00', '2021-07-04 18:00:00', '2021-07-20 10:00:00', '2022-10-10 10:00:00',
          '2023-05-05 05:05:05', '2024-01-31 22:00:00'] as $date) {
    $n++;
    $ids["dated-$n"] = $post(['post_title' => "Unit dated post $n", 'post_name' => "unit-dated-$n", 'post_content' => $simple, 'post_date' => $date,
        'post_author' => $users[['administrator', 'editor', 'author', 'special'][$n % 4]]]);
}
// One category with enough posts for three archive pages.
for ($i = 1; $i <= 12; $i++) {
    $ids["many-$i"] = $post(['post_title' => "Unit archive post $i", 'post_name' => "unit-many-$i", 'post_content' => $simple,
        'post_date' => sprintf('2022-03-%02d 08:00:00', $i), 'post_category' => [$cat['many']], 'tags_input' => []]);
}
wp_set_post_terms($ids['published'], [$cat['parent'], $cat['child'], $cat['grandchild'], $cat['special']], 'category');
wp_set_post_terms($ids['published'], $tags, 'post_tag');
wp_set_post_terms($ids['sticky-a'], [$cat['child']], 'category');
wp_set_post_terms($ids['classic'], [$cat['grandchild']], 'category');
wp_set_post_terms($ids['classic'], array_slice($tags, 0, 3), 'post_tag');
wp_set_post_terms($ids['private'], [$cat['parent']], 'category');
foreach (['aside', 'gallery', 'link', 'image', 'quote', 'status', 'video', 'audio', 'chat'] as $i => $format) {
    $ids["format-$format"] = $post(['post_title' => "Unit $format format", 'post_name' => "unit-format-$format", 'post_content' => $simple,
        'post_date' => sprintf('2021-09-%02d 08:00:00', $i + 1)]);
    set_post_format($ids["format-$format"], $format);
}
set_post_thumbnail($ids['published'], $attachments['landscape']);
set_post_thumbnail($ids['sticky-b'], $attachments['portrait']);
wp_update_post(['ID' => $attachments['small'], 'post_parent' => $ids['classic']]);

// Static core blocks in more than one configuration.
$static = [
    'text' => '<!-- wp:heading --><h2 class="wp-block-heading">Heading two</h2><!-- /wp:heading --><!-- wp:heading {"level":4,"textAlign":"center","anchor":"anchored"} --><h4 class="wp-block-heading has-text-align-center" id="anchored">Heading four</h4><!-- /wp:heading --><!-- wp:paragraph {"align":"right","dropCap":true,"fontSize":"large"} --><p class="has-drop-cap has-text-align-right has-large-font-size">Right aligned drop cap.</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"color":{"text":"#112233","background":"#ffeedd"}}} --><p class="has-text-color has-background" style="color:#112233;background-color:#ffeedd">Custom colours.</p><!-- /wp:paragraph --><!-- wp:list --><ul class="wp-block-list"><!-- wp:list-item --><li>One</li><!-- /wp:list-item --><!-- wp:list-item --><li>Two<!-- wp:list {"ordered":true,"start":3} --><ol start="3" class="wp-block-list"><!-- wp:list-item --><li>Nested</li><!-- /wp:list-item --></ol><!-- /wp:list --></li><!-- /wp:list-item --></ul><!-- /wp:list --><!-- wp:quote --><blockquote class="wp-block-quote"><!-- wp:paragraph --><p>Quoted text.</p><!-- /wp:paragraph --><cite>Someone</cite></blockquote><!-- /wp:quote --><!-- wp:pullquote --><figure class="wp-block-pullquote"><blockquote><p>Pulled quote.</p><cite>Source</cite></blockquote></figure><!-- /wp:pullquote --><!-- wp:code --><pre class="wp-block-code"><code>if (a &lt; b) { return "x"; }</code></pre><!-- /wp:code --><!-- wp:preformatted --><pre class="wp-block-preformatted">Pre   formatted
  text</pre><!-- /wp:preformatted --><!-- wp:verse --><pre class="wp-block-verse">A verse
  of two lines</pre><!-- /wp:verse --><!-- wp:details --><details class="wp-block-details"><summary>Summary</summary><!-- wp:paragraph {"placeholder":"Type / to add a hidden block"} --><p>Hidden detail.</p><!-- /wp:paragraph --></details><!-- /wp:details -->',
    'layout' => '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Constrained group.</p><!-- /wp:paragraph --></div><!-- /wp:group --><!-- wp:group {"layout":{"type":"flex","flexWrap":"nowrap","justifyContent":"space-between"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Row one</p><!-- /wp:paragraph --><!-- wp:paragraph --><p>Row two</p><!-- /wp:paragraph --></div><!-- /wp:group --><!-- wp:group {"layout":{"type":"grid","minimumColumnWidth":"12rem"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Grid one</p><!-- /wp:paragraph --><!-- wp:paragraph --><p>Grid two</p><!-- /wp:paragraph --></div><!-- /wp:group --><!-- wp:columns {"verticalAlignment":"center"} --><div class="wp-block-columns are-vertically-aligned-center"><!-- wp:column {"verticalAlignment":"center","width":"66.66%"} --><div class="wp-block-column is-vertically-aligned-center" style="flex-basis:66.66%"><!-- wp:paragraph --><p>Wide column.</p><!-- /wp:paragraph --></div><!-- /wp:column --><!-- wp:column {"verticalAlignment":"center","width":"33.33%"} --><div class="wp-block-column is-vertically-aligned-center" style="flex-basis:33.33%"><!-- wp:paragraph --><p>Narrow column.</p><!-- /wp:paragraph --></div><!-- /wp:column --></div><!-- /wp:columns --><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:separator {"className":"is-style-wide"} --><hr class="wp-block-separator has-alpha-channel-opacity is-style-wide"/><!-- /wp:separator --><!-- wp:spacer {"height":"40px"} --><div style="height:40px" aria-hidden="true" class="wp-block-spacer"></div><!-- /wp:spacer --><!-- wp:buttons {"layout":{"type":"flex","justifyContent":"center"}} --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="http://127.0.0.1:8081/">Home</a></div><!-- /wp:button --><!-- wp:button {"className":"is-style-outline","width":50} --><div class="wp-block-button has-custom-width wp-block-button__width-50 is-style-outline"><a class="wp-block-button__link wp-element-button">Outline</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
    'table' => '<!-- wp:table {"hasFixedLayout":true,"className":"is-style-stripes"} --><figure class="wp-block-table is-style-stripes"><table class="has-fixed-layout"><thead><tr><th>Name</th><th class="has-text-align-right" data-align="right">Value</th></tr></thead><tbody><tr><td>One</td><td class="has-text-align-right" data-align="right">1</td></tr><tr><td>Two &amp; three</td><td class="has-text-align-right" data-align="right">2</td></tr></tbody><tfoot><tr><td>Total</td><td class="has-text-align-right" data-align="right">3</td></tr></tfoot></table><figcaption class="wp-element-caption">Table caption</figcaption></figure><!-- /wp:table --><!-- wp:html --><div class="custom-html" data-x="1"><span>Custom HTML</span></div><!-- /wp:html --><!-- wp:shortcode -->[unknown_shortcode]<!-- /wp:shortcode --><!-- wp:footnotes /-->',
    'freeform' => "Text before any block, as old content has.\n\n<!-- wp:paragraph --><p>A block in the middle.</p><!-- /wp:paragraph -->\n\nText after it, with <b>markup</b>.\n<!-- wp:unknown/plugin-block {\"a\":1} --><div class=\"wp-block-unknown-plugin-block\">Saved markup of a block that is not registered.</div><!-- /wp:unknown/plugin-block -->\n<!-- wp:paragraph --><p>Unclosed block",
];
$media = "<!-- wp:image {\"id\":{$attachments['landscape']},\"sizeSlug\":\"large\",\"linkDestination\":\"none\"} --><figure class=\"wp-block-image size-large\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-landscape-1024x546.jpg\" alt=\"Alternative\" class=\"wp-image-{$attachments['landscape']}\"/><figcaption class=\"wp-element-caption\">Image caption</figcaption></figure><!-- /wp:image -->"
    . "<!-- wp:image {\"id\":{$attachments['portrait']},\"width\":\"200px\",\"sizeSlug\":\"full\",\"linkDestination\":\"media\",\"align\":\"right\"} --><figure class=\"wp-block-image alignright size-full is-resized\"><a href=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-portrait.png\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-portrait.png\" alt=\"\" class=\"wp-image-{$attachments['portrait']}\" style=\"width:200px\"/></a></figure><!-- /wp:image -->"
    . "<!-- wp:gallery {\"columns\":2,\"linkTo\":\"none\"} --><figure class=\"wp-block-gallery has-nested-images columns-2 is-cropped\"><!-- wp:image {\"id\":{$attachments['landscape']},\"sizeSlug\":\"large\",\"linkDestination\":\"none\"} --><figure class=\"wp-block-image size-large\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-landscape-1024x546.jpg\" alt=\"\" class=\"wp-image-{$attachments['landscape']}\"/></figure><!-- /wp:image --><!-- wp:image {\"id\":{$attachments['small']},\"sizeSlug\":\"full\",\"linkDestination\":\"none\"} --><figure class=\"wp-block-image size-full\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-small.gif\" alt=\"\" class=\"wp-image-{$attachments['small']}\"/></figure><!-- /wp:image --></figure><!-- /wp:gallery -->"
    . "<!-- wp:cover {\"url\":\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-landscape.jpg\",\"id\":{$attachments['landscape']},\"dimRatio\":50,\"isDark\":false} --><div class=\"wp-block-cover is-light\"><span aria-hidden=\"true\" class=\"wp-block-cover__background has-background-dim\"></span><img class=\"wp-block-cover__image-background wp-image-{$attachments['landscape']}\" alt=\"\" src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-landscape.jpg\" data-object-fit=\"cover\"/><div class=\"wp-block-cover__inner-container\"><!-- wp:paragraph {\"align\":\"center\",\"fontSize\":\"large\"} --><p class=\"has-text-align-center has-large-font-size\">Cover text</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->"
    . "<!-- wp:media-text {\"mediaId\":{$attachments['portrait']},\"mediaType\":\"image\"} --><div class=\"wp-block-media-text is-stacked-on-mobile\"><figure class=\"wp-block-media-text__media\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-portrait.png\" alt=\"\" class=\"wp-image-{$attachments['portrait']} size-full\"/></figure><div class=\"wp-block-media-text__content\"><!-- wp:paragraph --><p>Beside the media.</p><!-- /wp:paragraph --></div></div><!-- /wp:media-text -->"
    // An aligned image with a duotone filter: classic themes restore the outer
    // div and WP_Duotone::restore_image_outer_container moves the filter class.
    . "<!-- wp:image {\"id\":{$attachments['small']},\"sizeSlug\":\"full\",\"linkDestination\":\"none\",\"align\":\"left\",\"className\":\"framed\",\"style\":{\"color\":{\"duotone\":[\"#112233\",\"#ffeedd\"]}}} --><figure class=\"wp-block-image alignleft size-full framed\"><img src=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-small.gif\" alt=\"\" class=\"wp-image-{$attachments['small']}\"/></figure><!-- /wp:image -->"
    . "<!-- wp:file {\"id\":{$attachments['pdf']},\"href\":\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-document.pdf\"} --><div class=\"wp-block-file\"><a href=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-document.pdf\">unit-document</a><a href=\"http://127.0.0.1:8081/wp-content/uploads/2020/02/unit-document.pdf\" class=\"wp-block-file__button wp-element-button\" download>Download</a></div><!-- /wp:file -->";
$n = 0;
foreach ($static + ['media' => $media] as $name => $content) {
    $n++;
    $ids["blocks-$name"] = $post(['post_title' => "Unit static blocks: $name", 'post_name' => "unit-blocks-$name", 'post_content' => $content,
        'post_date' => sprintf('2023-01-%02d 09:00:00', $n)]);
}
// Every registered dynamic core block, with default attributes, one post each.
// The list comes from the reference registry, so a new core block is covered
// without anyone having to remember to add it.
$n = 0;
foreach (WP_Block_Type_Registry::get_instance()->get_all_registered() as $name => $type) {
    if (!str_starts_with($name, 'core/') || !$type->is_dynamic()) { continue; }
    $n++;
    $short = substr($name, 5);
    $ids["dynamic-$short"] = $post(['post_title' => "Unit dynamic block: $short", 'post_name' => "unit-dynamic-$short",
        'post_content' => "<!-- wp:$short /-->\n<!-- wp:paragraph --><p>After the $short block.</p><!-- /wp:paragraph -->",
        'post_date' => sprintf('2023-%02d-%02d 09:00:00', 2 + intdiv($n, 28), 1 + $n % 28), 'comment_status' => 'closed']);
}
// Dynamic blocks that only do something with attributes or inner blocks.
$configured = [
    'query' => '<!-- wp:query {"queryId":1,"query":{"perPage":3,"postType":"post","order":"asc","orderBy":"title","inherit":false}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title {"isLink":true} /--><!-- wp:post-date /--><!-- wp:post-excerpt {"moreText":"Continue"} /--><!-- wp:post-terms {"term":"category"} /--><!-- /wp:post-template --><!-- wp:query-pagination --><!-- wp:query-pagination-previous /--><!-- wp:query-pagination-numbers /--><!-- wp:query-pagination-next /--><!-- /wp:query-pagination --><!-- wp:query-no-results --><!-- wp:paragraph --><p>Nothing found.</p><!-- /wp:paragraph --><!-- /wp:query-no-results --></div><!-- /wp:query -->',
    'lists' => '<!-- wp:latest-posts {"postsToShow":3,"displayPostDate":true,"displayAuthor":true,"displayPostContent":true,"excerptLength":12} /--><!-- wp:latest-comments {"commentsToShow":3,"displayAvatar":false} /--><!-- wp:archives {"showPostCounts":true,"type":"yearly"} /--><!-- wp:archives {"displayAsDropdown":true} /--><!-- wp:categories {"showHierarchy":true,"showPostCounts":true} /--><!-- wp:categories {"displayAsDropdown":true,"showEmpty":true} /--><!-- wp:tag-cloud {"numberOfTags":5,"showTagCounts":true} /--><!-- wp:calendar {"month":7,"year":2021} /--><!-- wp:search {"label":"Find","buttonText":"Go","buttonPosition":"button-inside"} /--><!-- wp:page-list /--><!-- wp:loginout {"displayLoginAsForm":true} /-->',
    'navigation' => '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-link {"label":"Home","url":"/","kind":"custom"} /--><!-- wp:navigation-submenu {"label":"More","url":"#"} --><!-- wp:navigation-link {"label":"Child","url":"/?p=1","kind":"custom"} /--><!-- /wp:navigation-submenu --><!-- wp:home-link {"label":"Start"} /--><!-- /wp:navigation --><!-- wp:social-links --><ul class="wp-block-social-links"><!-- wp:social-link {"url":"http://example.test/feed","service":"feed"} /--><!-- wp:social-link {"url":"mailto:a@example.test","service":"mail"} /--></ul><!-- /wp:social-links -->',
    'post' => '<!-- wp:post-title {"level":3} /--><!-- wp:post-author {"showBio":true,"byline":"By"} /--><!-- wp:post-author-name /--><!-- wp:post-author-biography /--><!-- wp:post-date {"format":"l, F jS, Y g:i a"} /--><!-- wp:post-featured-image {"isLink":true,"sizeSlug":"medium"} /--><!-- wp:post-terms {"term":"post_tag","separator":" | "} /--><!-- wp:post-navigation-link {"type":"previous"} /--><!-- wp:post-navigation-link /--><!-- wp:read-more {"content":"Read on"} /--><!-- wp:post-comments-count /--><!-- wp:post-comments-link /--><!-- wp:avatar {"size":48} /--><!-- wp:site-title /--><!-- wp:site-tagline /--><!-- wp:site-logo /-->',
];
$n = 0;
foreach ($configured as $name => $content) {
    $n++;
    $ids["configured-$name"] = $post(['post_title' => "Unit configured blocks: $name", 'post_name' => "unit-configured-$name", 'post_content' => $content,
        'post_date' => sprintf('2023-08-%02d 09:00:00', $n)]);
}
set_post_thumbnail($ids['configured-post'], $attachments['landscape']);
wp_set_post_terms($ids['configured-post'], array_slice($tags, 3, 4), 'post_tag');

// Pages: hierarchy, a custom template choice, and the static front page pair.
$ids['page-parent'] = $post(['post_type' => 'page', 'post_title' => 'Unit parent page', 'post_name' => 'unit-parent-page', 'post_content' => $simple, 'post_date' => '2019-01-01 10:00:00', 'menu_order' => 2]);
$ids['page-child'] = $post(['post_type' => 'page', 'post_title' => 'Unit child page', 'post_name' => 'unit-child-page', 'post_content' => $simple, 'post_date' => '2019-01-02 10:00:00', 'post_parent' => $ids['page-parent']]);
$ids['page-grandchild'] = $post(['post_type' => 'page', 'post_title' => 'Unit grandchild page', 'post_name' => 'unit-grandchild-page', 'post_content' => $simple, 'post_date' => '2019-01-03 10:00:00', 'post_parent' => $ids['page-child']]);
$ids['page-private'] = $post(['post_type' => 'page', 'post_title' => 'Unit private page', 'post_name' => 'unit-private-page', 'post_content' => $simple, 'post_status' => 'private', 'post_date' => '2019-01-04 10:00:00']);
$ids['page-draft'] = $post(['post_type' => 'page', 'post_title' => 'Unit draft page', 'post_name' => 'unit-draft-page', 'post_content' => $simple, 'post_status' => 'draft', 'post_date' => '2019-01-05 10:00:00']);
$ids['page-template'] = $post(['post_type' => 'page', 'post_title' => 'Unit page with template', 'post_name' => 'unit-template-page', 'post_content' => $simple, 'post_date' => '2019-01-06 10:00:00', 'comment_status' => 'open']);
update_post_meta($ids['page-template'], '_wp_page_template', 'page-no-title');
$ids['front'] = $post(['post_type' => 'page', 'post_title' => 'Unit front page', 'post_name' => 'wprs-unit-front', 'post_content' => $configured['lists'], 'post_date' => '2019-01-07 10:00:00']);
$ids['blog'] = $post(['post_type' => 'page', 'post_title' => 'Unit blog page', 'post_name' => 'wprs-unit-blog', 'post_content' => '', 'post_date' => '2019-01-08 10:00:00']);

// Comments: a four-level thread, enough for several comment pages, every
// approval state, a registered author, pings and text that needs escaping.
$comment = static function (int $post_id, string $content, array $extra = []) use ($ok) {
    static $minute = 0;
    $minute++;
    $date = gmdate('Y-m-d H:i:s', gmmktime(12, 0, 0, 4, 1, 2020) + 60 * $minute);
    return $ok(wp_insert_comment($extra + ['comment_post_ID' => $post_id, 'comment_author' => 'Unit reader', 'comment_author_email' => 'reader@example.test',
        'comment_author_url' => 'http://example.test/reader', 'comment_author_IP' => '127.0.0.1', 'comment_content' => $content,
        'comment_approved' => 1, 'comment_date' => $date, 'comment_date_gmt' => $date]));
};
$parent = 0;
for ($depth = 1; $depth <= 5; $depth++) { $parent = $comment($ids['published'], "Thread level $depth.", ['comment_parent' => $parent]); }
for ($i = 1; $i <= 17; $i++) { $comment($ids['published'], "Flat comment $i with <b>bold</b> & a link http://example.test/$i."); }
$comment($ids['published'], 'By a registered author.', ['user_id' => $users['author'], 'comment_author' => 'Unit Author', 'comment_author_email' => 'unit_author@example.test']);
$comment($ids['published'], 'Held for moderation.', ['comment_approved' => 0]);
$comment($ids['published'], 'Marked as spam.', ['comment_approved' => 'spam']);
$comment($ids['published'], 'Moved to trash.', ['comment_approved' => 'trash']);
$comment($ids['published'], 'A pingback excerpt [&#8230;]', ['comment_type' => 'pingback', 'comment_author' => 'Other site', 'comment_author_email' => '']);
$comment($ids['published'], 'A trackback excerpt.', ['comment_type' => 'trackback', 'comment_author' => 'Another site', 'comment_author_email' => '']);
$comment($ids['password'], 'Comment on a protected post.');
$comment($ids['private'], 'Comment on a private post.');
$comment($ids['closed'], 'Comment left before comments were closed.');
$comment($ids['page-template'], 'Comment on a page.');
$comment($ids['sticky-a'], 'Ünïcode “quotes” — and <script>alert(1)</script> text.', ['comment_author' => 'Zoë <i>O’Brien</i>']);

// A navigation menu, a template edited in the database, and edited global styles.
$ok(wp_insert_post(['post_type' => 'wp_navigation', 'post_status' => 'publish', 'post_title' => 'Unit navigation', 'post_name' => 'unit-navigation',
    'post_date' => '2019-01-09 10:00:00', 'post_date_gmt' => '2019-01-09 10:00:00',
    'post_content' => '<!-- wp:navigation-link {"label":"Unit parent page","type":"page","id":' . $ids['page-parent'] . ',"url":"http://127.0.0.1:8081/?page_id=' . $ids['page-parent'] . '","kind":"post-type"} /--><!-- wp:navigation-submenu {"label":"Posts","url":"http://127.0.0.1:8081/"} --><!-- wp:navigation-link {"label":"Published","type":"post","id":' . $ids['published'] . ',"url":"http://127.0.0.1:8081/?p=' . $ids['published'] . '","kind":"post-type"} /--><!-- /wp:navigation-submenu -->'], true));
foreach (['page' => '<!-- wp:template-part {"slug":"header"} /--><!-- wp:group {"tagName":"main","layout":{"type":"constrained"}} --><main class="wp-block-group"><!-- wp:paragraph --><p>Page template edited in the database.</p><!-- /wp:paragraph --><!-- wp:post-title /--><!-- wp:post-content /--></main><!-- /wp:group --><!-- wp:template-part {"slug":"footer"} /-->'] as $slug => $content) {
    $template = $ok(wp_insert_post(['post_type' => 'wp_template', 'post_status' => 'publish', 'post_name' => $slug, 'post_title' => "Unit $slug template",
        'post_content' => $content, 'post_date' => '2019-01-10 10:00:00', 'post_date_gmt' => '2019-01-10 10:00:00'], true));
    wp_set_object_terms($template, get_stylesheet(), 'wp_theme');
}
$part = $ok(wp_insert_post(['post_type' => 'wp_template_part', 'post_status' => 'publish', 'post_name' => 'footer', 'post_title' => 'Unit footer part',
    'post_content' => '<!-- wp:paragraph {"align":"center"} --><p class="has-text-align-center">Footer part edited in the database.</p><!-- /wp:paragraph -->',
    'post_date' => '2019-01-11 10:00:00', 'post_date_gmt' => '2019-01-11 10:00:00'], true));
wp_set_object_terms($part, get_stylesheet(), 'wp_theme');
wp_set_object_terms($part, 'footer', 'wp_template_part_area');
$styles = WP_Theme_JSON_Resolver::get_user_global_styles_post_id();
$ok(wp_update_post(['ID' => $styles, 'post_date' => '2019-01-12 10:00:00', 'post_date_gmt' => '2019-01-12 10:00:00',
    'post_content' => wp_json_encode(['version' => WP_Theme_JSON::LATEST_SCHEMA, 'isGlobalStylesUserThemeJSON' => true,
        'settings' => ['color' => ['palette' => ['custom' => [['slug' => 'unit-accent', 'name' => 'Unit accent', 'color' => '#aa3366']]]]],
        'styles' => ['color' => ['background' => '#fdfdf0'], 'elements' => ['link' => ['color' => ['text' => 'var(--wp--preset--color--unit-accent)']]],
                     'blocks' => ['core/heading' => ['typography' => ['letterSpacing' => '0.02em']]]]])], true));
update_option('wprs_unit_fixture', '2', false);
echo count($ids) . " unit fixture posts and pages created\n";
