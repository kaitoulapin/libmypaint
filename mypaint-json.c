/* SPDX-License-Identifier: ISC */
/* SPDX-FileCopyrightText: 2026 libmypaint contributors */

#include <stdio.h>
#include <json.h>

#if defined(__GNUC__) && !defined(_WIN32)
#define JSON_INTERNAL __attribute__((visibility("hidden")))
#else
#define JSON_INTERNAL
#endif

typedef int (*JsonPropertyVisitor)(void *context, const char *name, json_object *value);

/* Adapt the json-c iteration macro and array index types across versions. */
JSON_INTERNAL void
mypaint_json_visit(json_object *object, void *context, JsonPropertyVisitor visit)
{
    json_object_object_foreach(object, name, value) {
        if (!visit(context, name, value)) break;
    }
}

JSON_INTERNAL size_t
mypaint_json_array_len(json_object *object)
{
    if (!json_object_is_type(object, json_type_array)) return (size_t)-1;
    return json_object_array_length(object);
}

JSON_INTERNAL int
mypaint_json_mapping_point(json_object *array, size_t index, float point[2])
{
    json_object *entry = json_object_array_get_idx(array, index);
    if (!json_object_is_type(entry, json_type_array)) return 0;
    point[0] = json_object_get_double(json_object_array_get_idx(entry, 0));
    point[1] = json_object_get_double(json_object_array_get_idx(entry, 1));
    return 1;
}

JSON_INTERNAL FILE *
mypaint_json_stderr(void)
{
    return stderr;
}

#undef JSON_INTERNAL
