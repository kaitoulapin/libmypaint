#include "rng-double.h"

#include <stdio.h>

#include "testutils.h"

static int
expect_double(double expected, double actual, const char *description)
{
    if (actual == expected) return 1;
    fprintf(stderr, "%s: expected %.17g, got %.17g\n", description, expected, actual);
    return 0;
}

int
test_rng_double_smoke(void *user_data)
{
    register int m; double a[2009];

    RngDouble* gen = rng_double_new(310952L);
    for (m=0;m<2009;m++) rng_double_get_array(gen, a, 1009);
    printf("%.20f\n", a[0]);

    int passed = expect_double(0.13283300318196644696, a[0], "1009-element batches");

    // XXX: possible issue in original impl:
    // in the original test from D.Knuth, the internal state (ran_u) was tested
    // directly and the result was then the same for both of these cases
    // assert(ran_u[0] == 0.36410514377569680455);
    // in the int version, a is tested like we do here and also gives same result for the two cases
    // this is not the case here though?

    rng_double_free(gen);

    gen = rng_double_new(310952L);
    for (m=0;m<1009;m++) rng_double_get_array(gen, a, 2009);
    printf("%.20f\n", a[0]);

    passed &= expect_double(0.64694669426788964373, a[0], "2009-element batches");

    rng_double_free(gen);

    return passed;
}

static int
check_streams(RngDouble *positive, RngDouble *negative)
{
    /* Values from the C implementation, on either side of two refills. */
    static const struct {
        int index;
        double positive, negative;
    } samples[] = {
        { 0, 0x1.dfc65fabb8662p-1, 0x1.607dbc6b8a21cp-2},
        { 9, 0x1.0e3ecb875cb0cp-2, 0x1.e2455149e58b0p-2},
        {10, 0x1.0354f67b98dcap-1, 0x1.a6079041b8356p-1},
        {19, 0x1.a0078fed4a0b0p-4, 0x1.42649bff2c374p-1},
        {20, 0x1.813bf5f1ae632p-1, 0x1.948b095927938p-3}
    };
    int passed = 1;
    size_t sample = 0;
    for (int i = 0; sample < TEST_CASES_NUMBER(samples); ++i) {
        double a = rng_double_next(positive);
        double b = rng_double_next(negative);
        if (i == samples[sample].index) {
            passed &= expect_double(samples[sample].positive, a, "positive seed");
            passed &= expect_double(samples[sample].negative, b, "negative seed");
            ++sample;
        }
    }
    return passed;
}

static int
test_rng_double_streams(void *user_data)
{
    RngDouble *positive = rng_double_new(1000L);
    RngDouble *negative = rng_double_new(-1L);
    int passed = check_streams(positive, negative);
    /* Reseeding drops the partially consumed buffer and uses the low 30 bits. */
    rng_double_set_seed(positive, 0x40000000L + 1000L);
    rng_double_set_seed(negative, 0x3fffffffL);
    passed &= check_streams(positive, negative);
    rng_double_free(positive);
    rng_double_free(negative);
    return passed;
}

static int
test_rng_double_mixed_calls(void *user_data)
{
    RngDouble *gen = rng_double_new(1000L);
    double buffer[11];
    buffer[10] = -1.0;
    rng_double_next(gen);
    rng_double_get_array(gen, buffer, 10);
    int passed = expect_double(0x1.0354f67b98dcap-1, buffer[0], "batch first");
    passed &= expect_double(0x1.a0078fed4a0b0p-4, buffer[9], "batch last");
    passed &= expect_double(-1.0, buffer[10], "batch end sentinel");
    /* The bulk call advances the generator but preserves the scalar samples in its buffer. */
    passed &= expect_double(0x1.ee4e732bd2274p-1, rng_double_next(gen), "buffered sample");
    for (int i = 2; i < 10; ++i) rng_double_next(gen);
    passed &= expect_double(0x1.e51a274fa0cfcp-1, rng_double_next(gen), "refill after batch");
    rng_double_free(gen);
    return passed;
}

int
main(int argc, char **argv)
{
    TestCase test_cases[] = {
        {"/rng/double/smoke", test_rng_double_smoke, NULL},
        {"/rng/double/streams", test_rng_double_streams, NULL},
        {"/rng/double/mixed-calls", test_rng_double_mixed_calls, NULL}
    };

    return test_cases_run(argc, argv, test_cases, TEST_CASES_NUMBER(test_cases), 0);
}
