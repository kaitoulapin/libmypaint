
#include "mypaint-brush.h"

#include "testutils.h"

#include <math.h>
#include <stddef.h> // For NULL
#include <string.h>

int
test_brush_load_succeeds(void *user_data)
{
    char *input_json = read_file((char *) user_data);
    MyPaintBrush *brush = mypaint_brush_new();
    int result = mypaint_brush_from_string(brush, input_json);
    mypaint_brush_unref(brush);
    return result;
}

int
test_brush_load_fails(void *user_data)
{
    char *input_json = read_file((char *) user_data);
    MyPaintBrush *brush = mypaint_brush_new();
    int result = mypaint_brush_from_string(brush, input_json);
    mypaint_brush_unref(brush);
    return ! result;
}

static int
test_brush_metadata(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new();
    if (!brush) return FALSE;
    mypaint_brush_from_defaults(brush);

    int passed = TRUE;
    for (int i = 0; i < MYPAINT_BRUSH_SETTINGS_COUNT; i++) {
        const MyPaintBrushSetting id = (MyPaintBrushSetting)i;
        const MyPaintBrushSettingInfo *info = mypaint_brush_setting_info(id);
        passed &= mypaint_brush_setting_info(id) == info;
        passed &= mypaint_brush_setting_from_cname(info->cname) == id;
        passed &= mypaint_brush_setting_info_get_name(info)[0] != '\0';
        passed &= mypaint_brush_setting_info_get_tooltip(info)[0] != '\0';
        passed &= mypaint_brush_get_base_value(brush, id) == info->def;
    }
    for (int i = 0; i < MYPAINT_BRUSH_INPUTS_COUNT; i++) {
        const MyPaintBrushInput id = (MyPaintBrushInput)i;
        const MyPaintBrushInputInfo *info = mypaint_brush_input_info(id);
        passed &= mypaint_brush_input_info(id) == info;
        passed &= mypaint_brush_input_from_cname(info->cname) == id;
        passed &= mypaint_brush_input_info_get_name(info)[0] != '\0';
        passed &= mypaint_brush_input_info_get_tooltip(info)[0] != '\0';
    }
    passed &= mypaint_brush_setting_from_cname("OPAQUE") == (MyPaintBrushSetting)-1;
    passed &= mypaint_brush_input_from_cname("pressure_extra") == (MyPaintBrushInput)-1;
    char long_name[256];
    memset(long_name, 'x', sizeof long_name - 1);
    long_name[sizeof long_name - 1] = '\0';
    passed &= mypaint_brush_setting_from_cname(long_name) == (MyPaintBrushSetting)-1;
    passed &= mypaint_brush_input_from_cname(long_name) == (MyPaintBrushInput)-1;
    mypaint_brush_unref(brush);
    return expect_true(passed, "Brush metadata round-trips and agrees with brush defaults");
}

static int
test_preset_overlay(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new();
    if (!brush) return FALSE;
    mypaint_brush_from_defaults(brush);

    const char *relaxed = "{/* comment */ 'version':'3', 'settings':{"
        "'opaque':{'base_value':false, 'base_value':'0.25',"
        "'inputs':{'pressure':[[0,'0.125'],[1,true],],},},},}";
    int passed = mypaint_brush_from_string(brush, relaxed);
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE) == 0.25f;
    passed &= mypaint_brush_get_mapping_n(brush, MYPAINT_BRUSH_SETTING_OPAQUE,
                                         MYPAINT_BRUSH_INPUT_PRESSURE) == 2;
    float x = -1.0f, y = -1.0f;
    mypaint_brush_get_mapping_point(brush, MYPAINT_BRUSH_SETTING_OPAQUE,
                                    MYPAINT_BRUSH_INPUT_PRESSURE, 0, &x, &y);
    passed &= x == 0.0f && y == 0.125f;

    const char *partial = "{\"version\":3,\"settings\":{"
        "\"opaque\":{\"base_value\":0.5,\"inputs\":{\"random\":[[]]}},"
        "\"hardness\":{\"base_value\":0.375,\"inputs\":{}}}}";
    passed &= mypaint_brush_from_string(brush, partial) != 0;
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE) == 0.5f;
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_HARDNESS) == 0.375f;
    passed &= mypaint_brush_get_mapping_n(brush, MYPAINT_BRUSH_SETTING_OPAQUE,
                                         MYPAINT_BRUSH_INPUT_PRESSURE) == 2;

    mypaint_brush_from_defaults(brush);
    passed &= mypaint_brush_get_mapping_n(brush, MYPAINT_BRUSH_SETTING_OPAQUE,
                                         MYPAINT_BRUSH_INPUT_PRESSURE) == 0;
    passed &= mypaint_brush_get_mapping_n(brush, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY,
                                         MYPAINT_BRUSH_INPUT_PRESSURE) == 2;
    mypaint_brush_unref(brush);
    return expect_true(passed, "Preset overlays retain v3 coercion, partial application and defaults");
}

static int
test_invalid_containers(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new();
    if (!brush) return FALSE;
    mypaint_brush_from_defaults(brush);

    int passed = !mypaint_brush_from_string(brush, "{\"version\":3,\"settings\":[]}");
    const char *invalid_inputs = "{\"version\":3,\"settings\":{"
        "\"opaque\":{\"base_value\":0.25,\"inputs\":true}}}";
    passed &= !mypaint_brush_from_string(brush, invalid_inputs);
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE) == 0.25f;

    const char *invalid_point = "{\"version\":3,\"settings\":{"
        "\"opaque_multiply\":{\"base_value\":0.5,\"inputs\":{\"pressure\":[[0,1],null,[1,0]]}},"
        "\"hardness\":{\"base_value\":0.375,\"inputs\":{}}}}";
    passed &= mypaint_brush_from_string(brush, invalid_point) != 0;
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_HARDNESS) == 0.375f;
    passed &= mypaint_brush_get_mapping_n(brush, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY,
                                         MYPAINT_BRUSH_INPUT_PRESSURE) == 2;
    float x = -1.0f, y = -1.0f;
    mypaint_brush_get_mapping_point(brush, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY,
                                    MYPAINT_BRUSH_INPUT_PRESSURE, 0, &x, &y);
    passed &= x == 0.0f && y == 0.0f;
    mypaint_brush_unref(brush);
    return expect_true(passed, "Malformed containers leave existing curves intact and later settings load");
}

static int
test_preset_legacy_numbers(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new();
    if (!brush) return FALSE;
    mypaint_brush_from_defaults(brush);

    const char *input = "{\"version\":3,\"settings\":{"
        "\"opaque\":{\"base_value\":-0,\"inputs\":{\"pressure\":[[-0,-0.0],[1,-0e0]]}},"
        "\"hardness\":{\"base_value\":9999999999999999999999999,\"inputs\":{}}}}";
    int passed = mypaint_brush_from_string(brush, input);
    const float opacity = mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE);
    passed &= opacity == 0.0f && !signbit(opacity);
    const float hardness = mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_HARDNESS);
    passed &= hardness == 0x1p64f;
    float x, y;
    mypaint_brush_get_mapping_point(brush, MYPAINT_BRUSH_SETTING_OPAQUE,
                                    MYPAINT_BRUSH_INPUT_PRESSURE, 0, &x, &y);
    passed &= x == 0.0f && !signbit(x) && y == 0.0f && signbit(y);

    const char *legacy = "/* version 3 */ {'version':003, 'settings':{"
        "'opaque':{'base_value':infinity,'inputs':{}},"
        "'hardness':{'base_value':nan,'inputs':{}}}} /* trailing comment";
    passed &= mypaint_brush_from_string(brush, legacy) != 0;
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE) == INFINITY;
    passed &= isnan(mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_HARDNESS));

    const char *invalid_escape = "/* legacy */ {'version':3,'settings':{"
        "'opaque':{'base_value':1,'inputs':{}}},'comment':'\\x21'}";
    passed &= !mypaint_brush_from_string(brush, invalid_escape);
    passed &= mypaint_brush_get_base_value(brush, MYPAINT_BRUSH_SETTING_OPAQUE) == INFINITY;

    mypaint_brush_unref(brush);
    return expect_true(passed, "Legacy presets preserve number spelling, saturation and signed zero");
}

int
main(int argc, char **argv)
{
    TestCase test_cases[] = {
        {"/brush/load/metadata", test_brush_metadata, NULL},
        {"/brush/load/preset-overlay", test_preset_overlay, NULL},
        {"/brush/load/invalid-containers", test_invalid_containers, NULL},
        {"/brush/load/legacy-numbers", test_preset_legacy_numbers, NULL},

        // Mostly or completely OK brushes.
        // Expect these to load with minimal warnings.
        {
            "/brush/load/good",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/impressionism.myb"
        },
        {
            "/brush/load/bad/some_unknown_settings",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/some_unknown_settings.myb"
        },
        {
            "/brush/load/bad/some_unknown_inputs",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/some_unknown_inputs.myb"
        },

        // Irrecoverably pathological brush data, missing global stuff
        // or entirely useless. We expect these to fail.
        {
            "/brush/load/bad/entirely_unknown_settings",
            test_brush_load_fails,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/entirely_unknown_settings.bad-myb"
        },
        {
            "/brush/load/bad/missing_settings",
            test_brush_load_fails,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/missing_settings.bad-myb"
        },
        {
            "/brush/load/bad/missing_version",
            test_brush_load_fails,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/missing_version.bad-myb"
        },
        {
            "/brush/load/bad/truncated",
            test_brush_load_fails,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/truncated.bad-myb"
        },
        {
            "/brush/load/bad/empty",
            test_brush_load_fails,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/empty.bad-myb"
        },

        // More individual bad settings. Covers dereferencing NULLs
        // deep down, bad data types, and any other potential segfaults
        // and gotchas we can think of.
        //
        // These should in general load, albeit with warnings.
        {
            "/brush/load/bad/bad_setting_types_1",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/bad_setting_types_1.myb"
        },
        {
            "/brush/load/bad/bad_setting_types_2",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/bad_setting_types_2.myb"
        },
        {
            "/brush/load/bad/bad_setting_types_3",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/bad_setting_types_3.myb"
        },
        {
            "/brush/load/bad/bad_setting_types_4",
            test_brush_load_succeeds,
            LIBMYPAINT_TESTING_ABS_TOP_SRCDIR
                "/tests/brushes/bad/bad_setting_types_4.myb"
        },
    };

    return test_cases_run(argc, argv, test_cases, TEST_CASES_NUMBER(test_cases), 0);
}
