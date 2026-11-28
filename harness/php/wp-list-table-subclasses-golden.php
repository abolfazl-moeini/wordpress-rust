<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/screen.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
require_once ABSPATH . 'wp-admin/includes/list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-application-passwords-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-themes-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-comments-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-post-comments-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-links-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-requests-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-data-export-requests-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-data-removal-requests-list-table.php';

function wprs_lts_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_lts_wire($key), wprs_lts_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

class Wprs_Mock_Theme {
    public $stylesheet;
    public $template;
    public $name;
    public $version;
    public $author;
    public $author_uri;
    public $description;
    public $tags;
    public $screenshot;
    public function __construct($d) {
        $this->stylesheet = $d['stylesheet'] ?? '';
        $this->template = $d['template'] ?? '';
        $this->name = $d['name'] ?? '';
        $this->version = $d['version'] ?? '';
        $this->author = $d['author'] ?? '';
        $this->author_uri = $d['author_uri'] ?? '';
        $this->description = $d['description'] ?? '';
        $this->tags = $d['tags'] ?? [];
        $this->screenshot = $d['screenshot'] ?? '';
    }
    public function get($h) {
        if ('Tags' === $h) return $this->tags;
        if ('Name' === $h) return $this->name;
        return '';
    }
    public function display($h, $markup = true, $translate = true) {
        $map = [
            'Name' => $this->name,
            'Version' => $this->version,
            'Author' => $this->author,
            'AuthorURI' => $this->author_uri,
            'Description' => $this->description,
        ];
        return $map[$h] ?? '';
    }
    public function get_stylesheet() { return $this->stylesheet; }
    public function get_template() { return $this->template; }
    public function get_screenshot() { return $this->screenshot; }
    public function parent() { return false; }
}

wp_set_current_user(1);

add_filter('admin_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/wp-admin/' . ltrim((string) $path, '/');
}, 9999, 2);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $GLOBALS['user_id'] = 1;
    $app_pw = new WP_Application_Passwords_List_Table(['screen' => 'profile']);
    $themes_tbl = new WP_Themes_List_Table(['screen' => 'themes']);
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;

        if ('app_pw_get_columns' === $fn) {
            $res = $app_pw->get_columns();
        } elseif ('app_pw_default_primary' === $fn) {
            $rm = new ReflectionMethod($app_pw, 'get_default_primary_column_name');
            $rm->setAccessible(true);
            $res = $rm->invoke($app_pw);
        } elseif ('app_pw_prepare_items' === $fn) {
            update_user_meta(1, WP_Application_Passwords::USERMETA_KEY_APPLICATION_PASSWORDS, $op[1]);
            $app_pw->prepare_items();
            $res = $app_pw->items;
            delete_user_meta(1, WP_Application_Passwords::USERMETA_KEY_APPLICATION_PASSWORDS);
        } elseif ('app_pw_column_name' === $fn) {
            ob_start(); $app_pw->column_name($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_column_created' === $fn) {
            ob_start(); $app_pw->column_created($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_column_last_used' === $fn) {
            ob_start(); $app_pw->column_last_used($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_column_last_ip' === $fn) {
            ob_start(); $app_pw->column_last_ip($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_column_revoke' === $fn) {
            ob_start(); $app_pw->column_revoke($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_column_default' === $fn) {
            $rm = new ReflectionMethod($app_pw, 'column_default');
            $rm->setAccessible(true);
            ob_start(); $rm->invoke($app_pw, $op[1], $op[2]); $res = ob_get_clean();
        } elseif ('app_pw_display_tablenav' === $fn) {
            $rm = new ReflectionMethod($app_pw, 'display_tablenav');
            $rm->setAccessible(true);
            ob_start(); $rm->invoke($app_pw, $op[1]); $res = ob_get_clean();
        } elseif ('app_pw_single_row' === $fn) {
            ob_start(); $app_pw->single_row($op[1]); $res = ob_get_clean();
        } elseif ('app_pw_print_js_template_row' === $fn) {
            ob_start(); $app_pw->print_js_template_row(); $res = ob_get_clean();
        } elseif ('themes_construct' === $fn) {
            $themes_tbl = new WP_Themes_List_Table(['screen' => $op[1]]);
            $rp = new ReflectionProperty(WP_List_Table::class, '_args');
            $rp->setAccessible(true);
            $a = $rp->getValue($themes_tbl);
            $res = (bool) ($a['ajax'] ?? false);
        } elseif ('themes_ajax_user_can' === $fn) {
            wp_set_current_user($op[1] ? 1 : 0);
            $res = $themes_tbl->ajax_user_can();
            wp_set_current_user(1);
        } elseif ('themes_get_columns' === $fn) {
            $res = $themes_tbl->get_columns();
        } elseif ('themes_prepare_items' === $fn) {
            // Set search_terms/features directly via prepare_items logic with provided list
            $_REQUEST['s'] = $op[3];
            $_REQUEST['features'] = $op[4];
            $rp_st = new ReflectionProperty(WP_Themes_List_Table::class, 'search_terms');
            $rp_st->setAccessible(true);
            $terms = $op[3] ? array_values(array_unique(array_filter(array_map('trim', explode(',', strtolower($op[3])))))) : [];
            $rp_st->setValue($themes_tbl, $terms);
            $themes_tbl->features = $op[4];
            $matched = [];
            foreach ($op[1] as $td) {
                if ($td['stylesheet'] === $op[2]) continue;
                $m = new Wprs_Mock_Theme($td);
                if (empty($terms) && empty($op[4]) || $themes_tbl->search_theme($m)) {
                    $matched[] = $td['stylesheet'];
                }
            }
            $themes_tbl->items = [];
            $res = $matched;
            unset($_REQUEST['s'], $_REQUEST['features']);
        } elseif ('themes_search_theme' === $fn) {
            $res = $themes_tbl->search_theme(new Wprs_Mock_Theme($op[1]));
        } elseif ('themes_no_items' === $fn) {
            ob_start(); $themes_tbl->no_items(); $res = ob_get_clean();
        } elseif ('themes_tablenav' === $fn) {
            ob_start(); $themes_tbl->tablenav($op[1]); $res = ob_get_clean();
        } elseif ('themes_display' === $fn) {
            ob_start(); $themes_tbl->display(); $html = ob_get_clean();
            $html = preg_replace('/<input type="hidden" id="_ajax_fetch_list_nonce"[^>]*><input type="hidden" name="_wp_http_referer"[^>]*>/', '', $html);
            $res = $html;
        } elseif ('themes_js_vars' === $fn) {
            $_REQUEST['s'] = $op[1];
            ob_start(); $themes_tbl->_js_vars($op[2] ?? []); $res = ob_get_clean();
            unset($_REQUEST['s']);
        } elseif ('post_comments_get_column_info' === $fn) {
            $pc = new WP_Post_Comments_List_Table(['screen' => 'edit-comments']);
            $rm = new ReflectionMethod($pc, 'get_column_info');
            $rm->setAccessible(true);
            $res = $rm->invoke($pc);
        } elseif ('post_comments_get_table_classes' === $fn) {
            $pc = new WP_Post_Comments_List_Table(['screen' => 'edit-comments']);
            $rm = new ReflectionMethod($pc, 'get_table_classes');
            $rm->setAccessible(true);
            $res = $rm->invoke($pc);
        } elseif ('post_comments_get_per_page' === $fn) {
            $pc = new WP_Post_Comments_List_Table(['screen' => 'edit-comments']);
            $res = $pc->get_per_page();
        } elseif ('post_comments_display' === $fn) {
            $pc = new WP_Post_Comments_List_Table(['screen' => 'edit-comments']);
            $pc->items = [];
            ob_start(); $pc->display((bool) $op[1]); $html = ob_get_clean();
            $html = preg_replace('/<input type="hidden" id="_ajax_fetch_list_nonce"[^>]*><input type="hidden" name="_wp_http_referer"[^>]*>/', '', $html);
            $res = $html;
        } elseif ('links_column_default' === $fn) {
            $lt = new WP_Links_List_Table(['screen' => 'link-manager']);
            ob_start(); $lt->column_default((object) ['link_id' => $op[2]], $op[1]); $res = ob_get_clean();
        } elseif ('privacy_export_aria_label' === $fn) {
            $et = new WP_Privacy_Data_Export_Requests_List_Table(['screen' => 'export-personal-data']);
            $rm = new ReflectionMethod($et, 'get_primary_column_aria_label');
            $rm->setAccessible(true);
            $res = $rm->invoke($et, (object) ['email' => $op[1]]);
        } elseif ('privacy_removal_aria_label' === $fn) {
            $rt = new WP_Privacy_Data_Removal_Requests_List_Table(['screen' => 'erase-personal-data']);
            $rm = new ReflectionMethod($rt, 'get_primary_column_aria_label');
            $rm->setAccessible(true);
            $res = $rm->invoke($rt, (object) ['email' => $op[1]]);
        }
        $expected[] = wprs_lts_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

$src_map = [
    'WP_Application_Passwords_List_Table::get_columns' => 'wp-admin/includes/class-wp-application-passwords-list-table.php',
    'WP_Themes_List_Table::__construct' => 'wp-admin/includes/class-wp-themes-list-table.php',
    'WP_Post_Comments_List_Table::get_column_info' => 'wp-admin/includes/class-wp-post-comments-list-table.php',
];

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src_map[$input['function']] . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
