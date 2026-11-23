<?php
// Private, disposable-fixture-only site editor contract states. Each state
// changes the reference before a case; the check transfers it to the
// target and restores the checkpoint afterwards.
//   state no-global-styles  the active theme has no user global styles post
//   state fresh-theme       ... and no wp_theme term (a fresh install)
//   state no-template-parts no stored wp_template_part posts at all
//   state custom-header     a published, customised header template part
//   state no-navigation     ... and no wp_navigation posts or classic menus
//   state site-editor       the state after an administrator first opened the
//                           site editor: the active theme's user global
//                           styles post exists
//   state post-locked       ... and the editor holds the edit lock on post 1
//   state fonts             ... and two installed font families (wprs-sans with
//                           three faces, one with invalid settings JSON;
//                           wprs-serif with one)
//   state menu-options      ... and the classic menu is auto-add and assigned
//                           to two theme locations
//   state private-styles    ... and that post private, then a second time
//                           password-protected (its title shows no prefix)
//   state v1-styles         ... and that post's content a version 1 theme.json
//                           (WP_Theme_JSON_Schema::migrate_v1_to_v2 renames)
//   state unversioned-styles ... and that post's content without a version
//                           (migrate() replaces it with an empty tree)
//   state spacing-scale-styles ... and that post's content a 120-step
//                           spacingScale (WP_Theme_JSON::compute_spacing_sizes)
//   state spacing-scale-string-styles ... and a spacingScale of numeric
//                           strings and a negative "*" increment, with an
//                           explicit spacing size (merge_spacing_sizes)
//   state preset-names-styles ... and presets and custom properties with
//                           non-ASCII and ordinal names (_wp_to_kebab_case),
//                           and a core/calendar palette (its legacy
//                           color.__experimentalSelector feature selector)
//   state <state> <id-file> also writes the global styles post's ID to
//                           id-file (site-editor and private-styles), so the
//                           check needs no WP-CLI call of its own for `{gs}`
//   state other-theme-template ... and a home template customised from
//                           Twenty Twenty-Four's file (origin theme)
//   state theme-twentytwentyfour, theme-twentytwentythree
//                           switch_theme() to that bundled theme; the next
//                           admin load runs check_theme_switched()
//   nonces                  prints {role: {current, previous}} heartbeat
//                           nonces for the admin-screens sessions
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Site editor contract requires the disposable reference'); }
$mode = $args[0];
if ($mode === 'nonces') {
    // The heartbeat nonce for the current and the previous tick (age 2),
    // bound to admin-screens-check.php's session tokens.
    $out = [];
    foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
        $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
        $token = 'wprs-admin-screen-' . $role . '-token-' . str_repeat('0', 16);
        $tick = wp_nonce_tick('heartbeat-nonce');
        $nonce = static function ($tick) use ($user, $token) {
            return substr(wp_hash($tick . '|heartbeat-nonce|' . $user->ID . '|' . $token, 'nonce'), -12, 10);
        };
        $out[$role] = ['current' => $nonce($tick), 'previous' => $nonce($tick - 1)];
    }
    echo json_encode($out);
    return;
}
if ($mode !== 'state') { throw new RuntimeException('Unknown site editor contract mode'); }
$state = $args[1];
$stylesheet = get_stylesheet();
$styles = static function () use ($stylesheet) {
    return get_posts(['post_type' => 'wp_global_styles', 'post_status' => 'any', 'numberposts' => -1, 'fields' => 'ids',
        'tax_query' => [['taxonomy' => 'wp_theme', 'field' => 'name', 'terms' => $stylesheet]]]);
};
switch ($state) {
    case 'no-global-styles':
    case 'fresh-theme':
        foreach ($styles() as $id) { wp_delete_post($id, true); }
        if ($state === 'fresh-theme') {
            foreach (get_posts(['post_type' => ['wp_template', 'wp_template_part'], 'post_status' => 'any', 'numberposts' => -1, 'fields' => 'ids']) as $id) { wp_delete_post($id, true); }
            $term = get_term_by('name', $stylesheet, 'wp_theme');
            if ($term) { wp_delete_term($term->term_id, 'wp_theme'); }
        }
        break;
    case 'no-template-parts':
        foreach (get_posts(['post_type' => 'wp_template_part', 'post_status' => 'any', 'numberposts' => -1, 'fields' => 'ids']) as $id) { wp_delete_post($id, true); }
        break;
    case 'custom-header':
        wp_set_current_user(1);
        $id = wp_insert_post(['post_type' => 'wp_template_part', 'post_status' => 'publish', 'post_name' => 'header',
            'post_title' => 'Header', 'post_date' => '2024-03-02 10:00:00', 'post_date_gmt' => '2024-03-02 02:00:00',
            'post_content' => "<!-- wp:group {\"layout\":{\"type\":\"constrained\"}} -->\n<div class=\"wp-block-group\"><!-- wp:site-title /-->\n\n<!-- wp:paragraph -->\n<p>Customised header</p>\n<!-- /wp:paragraph --></div>\n<!-- /wp:group -->",
            'tax_input' => ['wp_theme' => [$stylesheet], 'wp_template_part_area' => ['header']], 'meta_input' => ['origin' => 'theme']], true);
        if (is_wp_error($id)) { throw new RuntimeException('Custom header fixture failed'); }
        wp_set_current_user(0);
        break;
    case 'no-navigation':
        if ($state === 'no-navigation') {
            foreach (get_posts(['post_type' => 'wp_navigation', 'post_status' => 'any', 'numberposts' => -1, 'fields' => 'ids']) as $id) { wp_delete_post($id, true); }
            foreach (wp_get_nav_menus() as $menu) { wp_delete_nav_menu($menu->term_id); }
        }
        // Fall through: the post-locked and site editor states too.
    case 'fonts':
        if ($state === 'fonts') {
            $family = static function ($slug, $name, $settings) {
                $id = wp_insert_post(['post_type' => 'wp_font_family', 'post_status' => 'publish', 'post_name' => $slug,
                    'post_title' => $name, 'post_content' => wp_json_encode($settings)], true);
                if (is_wp_error($id)) { throw new RuntimeException('Font family fixture failed'); }
                return $id;
            };
            $face = static function ($parent, $content) {
                $id = wp_insert_post(['post_type' => 'wp_font_face', 'post_status' => 'publish', 'post_parent' => $parent,
                    'post_title' => 'face', 'post_content' => $content], true);
                if (is_wp_error($id)) { throw new RuntimeException('Font face fixture failed'); }
                return $id;
            };
            $sans = $family('wprs-sans', 'Wprs Sans', ['fontFamily' => '"Wprs Sans", sans-serif', 'preview' => 'http://127.0.0.1:8081/preview.svg']);
            $serif = $family('wprs-serif', 'Wprs Serif', ['fontFamily' => 'Wprs Serif, serif']);
            $face($sans, wp_slash(wp_json_encode(['src' => 'http://127.0.0.1:8081/wp-content/fonts/wprs-sans-400.woff2', 'fontWeight' => '400',
                'fontFamily' => 'Wprs Sans', 'fontStyle' => 'normal', 'unknownSetting' => 'dropped', 'unicodeRange' => 'U+0000-00FF'])));
            $face($sans, wp_slash(wp_json_encode(['fontFamily' => 'Wprs Sans', 'fontStyle' => 'italic', 'fontWeight' => '700',
                'src' => ['http://127.0.0.1:8081/a.woff2', 'http://127.0.0.1:8081/a.woff']])));
            $face($sans, 'not json');
            $face($serif, wp_slash(wp_json_encode(['fontFamily' => 'Wprs Serif', 'src' => 'http://127.0.0.1:8081/s.woff2'])));
        }
        // Fall through: the site editor state too.
    case 'menu-options':
        if ($state === 'menu-options') {
            $menu = get_term_by('slug', 'wprs-cap-menu', 'nav_menu');
            if (!$menu) { throw new RuntimeException('Missing fixture classic menu'); }
            update_option('nav_menu_options', ['auto_add' => [(int) $menu->term_id]]);
            set_theme_mod('nav_menu_locations', ['primary' => (int) $menu->term_id, 'footer' => (int) $menu->term_id, 'other' => 999]);
        }
        // Fall through: the post-locked check is false; the site editor state too.
    case 'post-locked':
        if ($state === 'post-locked') {
            $editor = get_user_by('login', 'wprs_editor');
            if (!$editor) { throw new RuntimeException('Missing fixture editor'); }
            // A lock far in the future stays current whatever the clock.
            update_post_meta(1, '_edit_lock', '9999999999:' . $editor->ID);
        }
        // Fall through: the site editor state too.
    case 'private-styles':
    case 'v1-styles':
    case 'unversioned-styles':
    case 'spacing-scale-styles':
    case 'spacing-scale-string-styles':
    case 'preset-names-styles':
    case 'unsafe-css-styles':
    case 'other-theme-template':
    case 'site-editor':
        wp_set_current_user(1);
        $id = WP_Theme_JSON_Resolver::get_user_global_styles_post_id();
        wp_set_current_user(0);
        if (!$id) { throw new RuntimeException('Site editor global styles post failed'); }
        if ($state === 'other-theme-template') {
            $post = wp_insert_post(['post_type' => 'wp_template', 'post_status' => 'publish', 'post_name' => 'home',
                'post_title' => 'Blog Home', 'post_content' => '<!-- wp:paragraph --><p>Old theme home</p><!-- /wp:paragraph -->',
                'tax_input' => ['wp_theme' => 'twentytwentyfour']], true);
            if (is_wp_error($post)) { throw new RuntimeException('Other theme template state failed'); }
            update_post_meta($post, 'origin', 'theme');
        }
        if ($state === 'private-styles') {
            $updated = $wpdb->update($wpdb->posts, ['post_status' => 'private', 'post_password' => 'secret', 'post_title' => 'Custom "Styles" -- private'], ['ID' => $id]);
            if (false === $updated) { throw new RuntimeException('Private global styles state failed'); }
            clean_post_cache($id);
        }
        $contents = [
            'v1-styles' => ['version' => 1, 'isGlobalStylesUserThemeJSON' => true, 'settings' => [
                'border' => ['customRadius' => false, 'color' => true],
                'spacing' => ['customPadding' => false, 'customMargin' => true],
                'typography' => ['customLineHeight' => false, 'lineHeight' => true],
                'color' => ['palette' => [['slug' => 'wprs-v1', 'color' => '#123456', 'name' => 'Version one']]],
                'blocks' => ['core/paragraph' => ['typography' => ['customLineHeight' => true]],
                    'core/group' => ['border' => ['customRadius' => true]]]],
                'styles' => ['color' => ['background' => 'var:preset|color|wprs-v1']]],
            'unversioned-styles' => ['isGlobalStylesUserThemeJSON' => true,
                'settings' => ['color' => ['palette' => [['slug' => 'wprs-none', 'color' => '#abcdef', 'name' => 'None']]]],
                'styles' => ['color' => ['background' => '#abcdef']]],
            'spacing-scale-styles' => ['version' => 3, 'isGlobalStylesUserThemeJSON' => true, 'settings' => ['spacing' => [
                'spacingScale' => ['steps' => 120, 'mediumStep' => 1.234, 'increment' => 0.25, 'operator' => '+', 'unit' => 'PX.']]]],
            'spacing-scale-string-styles' => ['version' => 3, 'isGlobalStylesUserThemeJSON' => true, 'settings' => ['spacing' => [
                'spacingScale' => ['steps' => '9', 'mediumStep' => '1.50', 'increment' => -2, 'operator' => '*', 'unit' => 'rem'],
                'spacingSizes' => [['slug' => '55', 'size' => '9px', 'name' => 'Extra']]]]],
            'preset-names-styles' => ['version' => 3, 'isGlobalStylesUserThemeJSON' => true, 'settings' => [
                'color' => ['palette' => [['slug' => 'Grün Äpfel', 'color' => '#0a0b0c', 'name' => 'Grün'],
                    ['slug' => 'item1st', 'color' => '#0d0e0f', 'name' => 'First'],
                    ['slug' => 'naïveCafé', 'color' => '#101112', 'name' => 'Café']]],
                'custom' => ['Größe' => ['ÜnterX' => '1px'], 'lineHeight1st' => '2', 'XMLHttpRequest' => '3'],
                'blocks' => ['core/calendar' => [
                    'color' => ['palette' => [['slug' => 'wprs-cal', 'color' => '#112233', 'name' => 'Cal']]],
                    'typography' => ['fontSizes' => [['slug' => 'Klein', 'size' => '11px', 'name' => 'Klein']]]]]],
                'styles' => ['color' => ['background' => 'var:preset|color|item-1st']]],
            'unsafe-css-styles' => ['version' => 3, 'isGlobalStylesUserThemeJSON' => true, 'settings' => [
                'layout' => ['contentSize' => 'expression(alert(1))', 'wideSize' => '1280px']],
                'styles' => [
                    'spacing' => ['blockGap' => 'expression(alert(1))'],
                    'blocks' => ['core/group' => [
                        'spacing' => ['blockGap' => 'expression(alert(1))'],
                        ':invalid' => ['color' => ['text' => '#111111']],
                        '-invalid' => ['color' => ['text' => '#222222']]]]]],
        ];
        if (isset($contents[$state])) {
            $updated = $wpdb->update($wpdb->posts, ['post_content' => wp_json_encode($contents[$state])], ['ID' => $id]);
            if (false === $updated) { throw new RuntimeException('Global styles content state failed'); }
            clean_post_cache($id);
        }
        if (isset($args[2])) {
            file_put_contents($args[2], (string) (int) $id);
        }
        break;
    case 'theme-twentytwentyfour':
    case 'theme-twentytwentythree':
        switch_theme(substr($state, strlen('theme-')));
        if (get_stylesheet() !== substr($state, strlen('theme-'))) { throw new RuntimeException('Theme switch state failed'); }
        break;
    default:
        throw new RuntimeException('Unknown site editor state');
}
echo "site editor state $state prepared\n";
