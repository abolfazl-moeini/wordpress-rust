"""Live block-template resolution evidence against the pinned PHP oracle."""
import json
import re
import subprocess


def cases(native, root, local, binary, config, selected):
    suite = 'theme:templates'
    if selected is not None and selected != suite:
        return []
    corpus = json.loads((local / 'corpus.json').read_text())
    names = {'home', 'post-published', 'post-second', 'post-third', 'post-private',
             'post-draft', 'post-future', 'post-password', 'post-page', 'category',
             'tag', 'author', 'date', 'search', 'page-two', '404', 'canonical', 'malformed'}
    paths = [row['path'] for row in corpus['cases'] if row['id'].removeprefix('http:') in names]
    inputs = local / 'theme-inputs.json'
    inputs.write_text(json.dumps(paths))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-check.php'), str(inputs)))
    result = subprocess.run([str(binary), 'query-check', '--templates', '--config', str(config), str(inputs)],
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError('Theme probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = [{'reference': want, 'wprs': got} for want, got in zip(expected, actual) if want != got]
    return [{'id': suite, 'kind': 'theme',
             'passed': len(actual) == len(expected) == len(names) and not differences,
             'programs': len(expected), 'differences': differences}]


def block_cases(native, root, local, binary, config, selected):
    suite = 'theme:dynamic-blocks'
    if selected is not None and selected != suite:
        return []
    paths = ['/?p=5', '/?p=6', '/?p=11', '/?page_id=12', '/?p=999999999', '/', '/?paged=2', '/?s=zzznomatch', '/?s=Harness', '/?s=Harness&paged=2', '/?cat=2', '/?tag=wprs-tag', '/?author=1', '/?m=202402', '/?m=2024', '/?m=20240229']
    blocks = [
        '<!-- wp:post-terms {"term":"category","style":{"typography":{"fontWeight":"300"}}} /-->',
        '<!-- wp:post-terms {"term":"post_tag","separator":"  ","prefix":"Tags: ","suffix":" done"} /-->',
        '<!-- wp:post-title {"style":{"typography":{"fontStyle":"italic","fontWeight":"300","lineHeight":"1.5","letterSpacing":"0.2em"},"spacing":{"margin":{"top":"0","bottom":"var:preset|spacing|30"}}}} /-->',
        '<!-- wp:page-list /-->',
        '<!-- wp:navigation {"overlayBackgroundColor":"base","overlayTextColor":"contrast","layout":{"type":"flex","justifyContent":"right","flexWrap":"wrap"}} /-->',
        '<!-- wp:navigation {"overlayMenu":"always","hasIcon":false} /-->',
        '<!-- wp:navigation {"icon":"menu","ariaLabel":"Main menu"} /-->',
        '<!-- wp:template-part {"slug":"header"} /-->',
        '<!-- wp:site-logo /-->',
        '<!-- wp:navigation-link {"label":"Blog","url":"#"} /-->',
        '<!-- wp:navigation {"overlayMenu":"never","layout":{"type":"flex","orientation":"vertical"}} --><!-- wp:navigation-link {"label":"Blog","url":"#"} /--><!-- wp:navigation-link {"label":"About","url":"#"} /--><!-- /wp:navigation -->',
        '<!-- wp:template-part {"slug":"footer"} /-->',
        '<!-- wp:template-part {"slug":"footer","tagName":"article","align":"full"} /-->',
        '<!-- wp:template-part {"slug":"footer","tagName":"HEADER"} /-->',
        '<!-- wp:template-part {"slug":"missing"} /-->',
        '<!-- wp:template-part {"slug":"header","theme":"missing"} /-->',
        '<!-- wp:quote --><blockquote class="wp-block-quote"><!-- wp:paragraph --><p>A quote.</p><!-- /wp:paragraph --></blockquote><!-- /wp:quote -->',
        '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex","justifyContent":"space-between","flexWrap":"nowrap"},"style":{"spacing":{"blockGap":"var:preset|spacing|30"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex","orientation":"vertical","verticalAlignment":"space-between"}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","justifyContent":"right"},"style":{"spacing":{"blockGap":"0.2em"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"},"style":{"spacing":{"blockGap":{"top":"10px","left":"20px"}}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"default"},"style":{"spacing":{"blockGap":"var:preset|spacing|40"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","contentSize":"600px","wideSize":"900px","justifyContent":"left"}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","wideSize":"900px"}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained"}} --><section class="outer"><div class="sibling">Before</div><div class="inner"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div></section><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained"},"style":{"spacing":{"padding":{"left":"var:preset|spacing|30","right":"0"}}}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:post-title /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/hidden-blog-heading"} /-->',
        '<!-- wp:post-date /-->',
        '<!-- wp:post-author-name /-->',
        '<!-- wp:post-author-name {"isLink":true,"textAlign":"right"} /-->',
        '<!-- wp:post-featured-image {"aspectRatio":"3/2"} /-->',
        '<!-- wp:post-date {"isLink":true,"textAlign":"right","fontSize":"small"} /-->',
        '<!-- wp:post-date {"displayType":"modified","format":"Y-m-d"} /-->',
        '<!-- wp:post-date {"datetime":"2024-02-29T04:00:00+00:00","format":"F j, Y H:i P"} /-->',
        '<!-- wp:post-date {"datetime":""} /-->',
        '<!-- wp:post-title {"level":1} /-->',
        '<!-- wp:post-title {"level":0,"isLink":true,"rel":"nofollow","linkTarget":"_blank"} /-->',
        '<!-- wp:post-title {"textAlign":"right","className":"custom custom","fontSize":"large","align":"wide","anchor":"post-heading"} /-->',
        '<!-- wp:post-content /-->',
        '<!-- wp:post-content {"tagName":"article","align":"full"} /-->',
        '<!-- wp:post-content {"tagName":"script"} /-->',
        '<!-- wp:site-title /-->',
        '<!-- wp:site-title {"level":0} /-->',
        '<!-- wp:site-title {"level":2,"isLink":false,"fontSize":"small"} /-->',
        '<!-- wp:site-tagline /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/template-query-loop"} /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/hidden-404"} /-->',
        '<!-- wp:query-title {"type":"archive","fontSize":"large"} /-->',
        '<!-- wp:term-description /-->',
        '<!-- wp:query-title {"type":"archive","showPrefix":false,"textAlign":"center","level":0} /-->',
        '<!-- wp:query-title {"type":"search","align":"wide","fontSize":"x-large"} /-->',
        '<!-- wp:query-title {"type":"search","showSearchTerm":false} /-->',
        '<!-- wp:search {"label":"Search","showLabel":false,"placeholder":"Type here...","buttonText":"Search"} /-->',
        '<!-- wp:search {"buttonPosition":"button-inside","buttonUseIcon":true} /-->',
        '<!-- wp:search {"buttonPosition":"no-button","showLabel":true,"label":"Find"} /-->',
        '<!-- wp:image {"sizeSlug":"full"} --><figure class="wp-block-image size-full"><img src="http://127.0.0.1:8081/a.png" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:image --><figure class="wp-block-image"><img alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:query {"query":{"inherit":true}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title /--><!-- wp:post-terms {"term":"category"} /--><!-- /wp:post-template --><!-- wp:query-no-results --><!-- wp:paragraph --><p>None.</p><!-- /wp:paragraph --><!-- /wp:query-no-results --></div><!-- /wp:query -->',
        '<!-- wp:query {"queryId":7,"query":{"inherit":true},"displayLayout":{"type":"flex","columns":3}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-date /--><!-- /wp:post-template --></div><!-- /wp:query -->',
    ]
    inputs = local / 'theme-block-inputs.json'
    inputs.write_text(json.dumps(paths))
    differences = []
    for block in blocks:
        fresh_request = (re.search(r'wp:navigation[ /]', block) is not None and '"overlayMenu":"never"' not in block) or '"slug":"header"' in block or 'wp:search' in block or 'hidden-404' in block
        if fresh_request:
            expected = []
            for path in paths:
                inputs.write_text(json.dumps([path]))
                expected.extend(json.loads(native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(inputs), block)))
            inputs.write_text(json.dumps(paths))
        else:
            expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(inputs), block))
        result = subprocess.run([str(binary), 'query-check', '--block', block, '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=60)
        if result.returncode:
            raise RuntimeError('Dynamic block probe failed: ' + result.stderr)
        actual = json.loads(result.stdout)
        if len(actual) != len(expected):
            differences.append({'block': block, 'count': [len(expected), len(actual)]})
        differences.extend({'block': block, 'reference': want, 'wprs': got}
                           for want, got in zip(expected, actual) if want != got)
    return [{'id': suite, 'kind': 'theme', 'passed': not differences,
             'programs': len(paths) * len(blocks), 'differences': differences}]


def pattern_cases(native, root, local, binary, selected):
    suite = 'theme:patterns'
    if selected is not None and selected != suite:
        return []
    slugs = ['twentytwentyfive/' + name for name in
             ['header', 'hidden-written-by', 'post-navigation', 'hidden-blog-heading', 'hidden-search',
              'comments', 'more-posts', 'template-query-loop', 'footer']]
    inputs = local / 'theme-pattern-inputs.json'
    inputs.write_text(json.dumps(slugs))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-patterns-check.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-pattern'],
                            input=''.join(json.dumps(slug) + '\n' for slug in slugs),
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError('Pattern probe failed: ' + result.stderr)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'slug': slug, 'reference': want, 'wprs': got}
                   for slug, want, got in zip(slugs, expected, actual) if want != got]
    return [{'id': suite, 'kind': 'theme', 'passed': len(actual) == len(slugs) and not differences,
             'programs': len(slugs), 'differences': differences}]
