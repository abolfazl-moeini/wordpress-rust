"""Date fields and timezone output from the Customizer date/time control."""

GOLDEN_SCRIPT = 'harness/php/customize-date-time-golden.php'
FUNCTION = 'WP_Customize_Date_Time_Control::content_template'
CASES = [
    {'date_format': 'F j, Y', 'timezone_string': 'Australia/Perth', 'gmt_offset': 8},
    {'date_format': 'd/m/Y', 'timezone_string': 'Asia/Kathmandu', 'gmt_offset': 0},
    {'date_format': 'Y-m-d', 'timezone_string': 'America/Phoenix', 'gmt_offset': 0},
    {'date_format': 'l, F j', 'timezone_string': '', 'gmt_offset': -5.5},
    {'date_format': 'Y Y-m-d', 'timezone_string': 'Invalid/Timezone', 'gmt_offset': 2},
    {'date_format': r'\Y d M y', 'timezone_string': '+05:45', 'gmt_offset': 0},
]
GOLDENS = {
    FUNCTION: ('wp-includes/customize/class-wp-customize-date-time-control.php', len(CASES)),
}


def programs_for(function):
    assert function == FUNCTION
    return CASES
