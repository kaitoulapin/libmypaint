#include "mypaint-mapping.h"
#include "testutils.h"

#include <math.h>
#include <stdio.h>

static int
expect_value(const char *label, float expected, float actual)
{
    if (actual == expected && (expected != 0.0f || !!signbit(actual) == !!signbit(expected))) {
        return 1;
    }
    fprintf(stderr, "%s: expected %a, got %a\n", label, (double)expected, (double)actual);
    return 0;
}

static int
test_constant(void *user_data)
{
    MyPaintMapping *mapping = mypaint_mapping_new(3);
    mypaint_mapping_set_base_value(mapping, -0.0f);
    int passed = expect_value("constant with null input", -0.0f,
                              mypaint_mapping_calculate(mapping, NULL));
    mypaint_mapping_set_n(mapping, 1, 2);
    mypaint_mapping_set_point(mapping, 1, 0, 0.0f, 1.0f);
    mypaint_mapping_set_point(mapping, 1, 1, 1.0f, 0.0f);
    float input[3];
    input[1] = 0.25f;
    passed &= expect_value("only the active input is used", 0.75f,
                           mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_set_n(mapping, 1, 0);
    passed &= expect_value("disabled input", -0.0f, mypaint_mapping_calculate(mapping, NULL));
    mypaint_mapping_free(mapping);
    return passed;
}

static int
test_segments(void *user_data)
{
    MyPaintMapping *mapping = mypaint_mapping_new(1);
    mypaint_mapping_set_n(mapping, 0, 5);
    mypaint_mapping_set_point(mapping, 0, 0, 0.0f, 1.0f);
    mypaint_mapping_set_point(mapping, 0, 1, 0.0f, 2.0f);
    mypaint_mapping_set_point(mapping, 0, 2, 1.0f, 4.0f);
    mypaint_mapping_set_point(mapping, 0, 3, 2.0f, 4.0f);
    mypaint_mapping_set_point(mapping, 0, 4, 3.0f, 0.0f);

    static const struct {
        float input;
        float expected;
        const char *label;
    } cases[] = {
        {-1.0f, 1.0f, "left extrapolation of a vertical segment"},
        {0.0f, 1.0f, "duplicate x uses the preceding segment"},
        {0.25f, 2.5f, "interpolation"},
        {1.5f, 4.0f, "flat segment"},
        {2.5f, 2.0f, "last segment"},
        {4.0f, -4.0f, "right extrapolation"},
    };
    int passed = 1;
    for (size_t i = 0; i < TEST_CASES_NUMBER(cases); ++i) {
        passed &= expect_value(cases[i].label, cases[i].expected,
                               mypaint_mapping_calculate_single_input(mapping, cases[i].input));
    }
    passed &= expect_value("unordered input stays at the first segment", 1.0f,
                           mypaint_mapping_calculate_single_input(mapping, NAN));
    mypaint_mapping_free(mapping);
    return passed;
}

static int
test_sparse(void *user_data)
{
    MyPaintMapping *mapping = mypaint_mapping_new(4);
    mypaint_mapping_set_base_value(mapping, 0.5f);
    mypaint_mapping_set_n(mapping, 0, 64);
    for (int i = 0; i < 64; ++i) {
        mypaint_mapping_set_point(mapping, 0, i, (float)i, (float)(2 * i));
    }
    mypaint_mapping_set_n(mapping, 3, 2);
    mypaint_mapping_set_point(mapping, 3, 0, 0.0f, 1.0f);
    mypaint_mapping_set_point(mapping, 3, 1, 1.0f, 2.0f);

    float input[4];
    input[0] = 64.0f;
    input[3] = 0.25f;
    int passed = expect_value("64 points and two active inputs", 129.75f,
                              mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_set_n(mapping, 0, 0);
    passed &= expect_value("deactivating the early input", 1.75f,
                           mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_set_n(mapping, 0, 64);
    passed &= expect_value("reactivating preserves the control points", 129.75f,
                           mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_free(mapping);
    return passed;
}

static int
test_wide_mapping(void *user_data)
{
    MyPaintMapping *mapping = mypaint_mapping_new(70);
    mypaint_mapping_set_base_value(mapping, 1.0f);
    mypaint_mapping_set_n(mapping, 0, 2);
    mypaint_mapping_set_point(mapping, 0, 0, 0.0f, 1e20f);
    mypaint_mapping_set_point(mapping, 0, 1, 1.0f, 1e20f);
    mypaint_mapping_set_n(mapping, 64, 2);
    mypaint_mapping_set_point(mapping, 64, 0, 0.0f, -1e20f);
    mypaint_mapping_set_point(mapping, 64, 1, 1.0f, -1e20f);
    mypaint_mapping_set_n(mapping, 69, 2);
    mypaint_mapping_set_point(mapping, 69, 0, 0.0f, 0.0f);
    mypaint_mapping_set_point(mapping, 69, 1, 1.0f, 4.0f);

    float input[70];
    input[0] = 0.125f;
    input[64] = 0.5f;
    input[69] = 0.25f;
    int passed = expect_value("ordered accumulation across the mask boundary", 1.0f,
                              mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_set_n(mapping, 0, 0);
    mypaint_mapping_set_n(mapping, 64, 0);
    passed &= expect_value("only a high input is active", 2.0f, mypaint_mapping_calculate(mapping, input));
    mypaint_mapping_set_n(mapping, 69, 0);
    passed &= expect_value("no active inputs", 1.0f, mypaint_mapping_calculate(mapping, NULL));
    mypaint_mapping_free(mapping);
    return passed;
}

int
main(int argc, char **argv)
{
    TestCase cases[] = {
        {"/mapping/constant", test_constant, NULL},
        {"/mapping/segments", test_segments, NULL},
        {"/mapping/sparse", test_sparse, NULL},
        {"/mapping/wide", test_wide_mapping, NULL},
    };
    return test_cases_run(argc, argv, cases, TEST_CASES_NUMBER(cases), 0);
}
