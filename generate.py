#!/usr/bin/env python
# libmypaint - The MyPaint Brush Library
# Copyright (C) 2007-2012 Martin Renold <martinxyz@gmx.ch>
# Copyright (C) 2012-2020 by the MyPaint Development Team.
#
# Permission to use, copy, modify, and/or distribute this software for any
# purpose with or without fee is hereby granted, provided that the above
# copyright notice and this permission notice appear in all copies.
#
# THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
# WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
# MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
# ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
# WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
# ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
# OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.


"Code generator, part of the build process."

from __future__ import absolute_import, division, print_function

import json
import json.decoder
import json.scanner
import os
import sys
from os.path import basename
from collections import namedtuple


PY3 = sys.version_info >= (3,)

# == JSON parser wrapper == #

# In order to get the line number from the original json file, this minimal
# wrapper of the standard parser produces tuples for string values where
# the first item is a (line, column) tuple. Complexity is quadratic due to
# naive (but convenient) calculations of lines/columns, so don't use this
# hack for anything heavy.


def _linecol(s, pos):
    ss = s[:pos]
    line = ss.count('\n') + 1
    column = len(ss[ss.rfind('\n') + 1:]) + 1
    return (line, column)


def _linecol_scanstring(s, end, *args, **kwds):
    result, real_end = json.decoder.py_scanstring(s, end, *args, **kwds)
    return (_linecol(s, end - 1), result), real_end


def _normalize(n):  # Strip away the linecol component from keys
    def _n(t):
        return t[1] if isinstance(t, tuple) else t
    if isinstance(n, dict):
        return {_n(k): _normalize(v) for k, v in n.items()}
    elif isinstance(n, list):
        return [_normalize(v) for v in n]
    else:
        return n


def loads(*args, **kwds):
    decoder = json.decoder.JSONDecoder()
    decoder.parse_string = _linecol_scanstring
    decoder.scan_once = json.scanner.py_make_scanner(decoder)
    return _normalize(decoder.decode(*args, **kwds))


# A basic translator comment is generated for each string,
# noting whether it is an input or a setting, and for tooltips
# stating which input/setting it belongs to.
#
# In addition to that, more descriptive addendums can be added
# for individual strings using the tcomment_x attributes, where
# x is either 'name' or 'tooltip'.

_SETTINGS = []  # brushsettings.settings
_SETTING_ORDER = [
    "internal_name",  # cname
    "tcomment_name",  # comment for translators (optional)
    "displayed_name",   # name
    "constant",
    "minimum",  # min
    "default",
    "maximum",  # max
    "tcomment_tooltip",  # comment for translators (optional)
    "tooltip",
]
_INPUTS = []  # brushsettings.inputs
_INPUT_ORDER = [
    "id",   # name
    "hard_minimum",   # hard_min
    "soft_minimum",   # soft_min
    "normal",
    "soft_maximum",   # soft_max
    "hard_maximum",     # hard_max
    "tcomment_name",  # comment for translators (optional)
    "displayed_name",  # dname
    "tcomment_tooltip",  # comment for translators (optional)
    "tooltip",
]
_STATES = []   # brushsettings.states

_ORIG_FILE = "brushsettings.json"


class _BrushSetting (namedtuple("_BrushSetting", _SETTING_ORDER)):

    def __init__(self, *args, **kwds):
        super(_BrushSetting, self).__init__()
        self.real_internal_name = self.internal_name[1]
        self.real_displayed_name = self.displayed_name[1]

    def validate(self):
        msg = "Failed to validate %s: %r" % (self.real_internal_name, self)
        if self.minimum and self.maximum:
            assert (self.minimum <= self.default), msg
            assert (self.maximum >= self.default), msg
            assert (self.minimum < self.maximum), msg
        assert self.default is not None


class _BrushInput (namedtuple("_BrushInput", _INPUT_ORDER)):

    def __init__(self, *args, **kwds):
        self.anything = "nothing"
        super(_BrushInput, self).__init__()
        self.real_id = self.id[1]
        self.real_displayed_name = self.displayed_name[1]

    def validate(self):
        msg = "Failed to validate %s: %r" % (self.real_id, self)
        if self.hard_maximum is not None:
            assert (self.hard_maximum >= self.soft_maximum), msg
            assert (self.hard_maximum >= self.normal), msg
        if self.hard_minimum is not None:
            assert (self.hard_minimum <= self.soft_minimum), msg
            assert (self.hard_minimum <= self.normal), msg
        if None not in (self.hard_maximum, self.hard_minimum):
            assert (self.hard_minimum < self.hard_maximum), msg
        assert self.normal is not None
        assert (self.soft_minimum < self.soft_maximum), msg
        assert (self.soft_minimum <= self.normal), msg
        assert (self.soft_maximum >= self.normal), msg


def _init_globals_from_json(filename):
    """Populate global variables above from the canonical JSON definition."""

    def with_comments(d):
        d.setdefault('tcomment_name', None)
        d.setdefault('tcomment_tooltip', None)
        return d

    flag = "r" if PY3 else "rb"
    with open(filename, flag) as fp:
        defs = loads(fp.read())
    for input_def in defs["inputs"]:
        input = _BrushInput(**with_comments(input_def))
        input.validate()
        _INPUTS.append(input)
    for setting_def in defs["settings"]:
        setting = _BrushSetting(**with_comments(setting_def))
        setting.validate()
        _SETTINGS.append(setting)
    for _, state_name in defs["states"]:
        _STATES.append(state_name)


def writefile(filename, s):
    """Write generated code if changed."""
    bn = basename(sys.argv[0])
    s = '// DO NOT EDIT - autogenerated by ' + bn + '\n\n' + s
    if os.path.exists(filename) and open(filename).read() == s:
        print('Checked {}: up to date, not rewritten'.format(filename))
    else:
        print('Writing {}'.format(filename))
        open(filename, 'w').write(s)


def generate_enum(enum_name, enum_prefix, count_name, items):

    indent = " " * 4
    begin = "typedef enum {\n"
    end = "} %s;\n" % enum_name

    entries = []
    for idx, name in items:
        entries.append(indent + enum_prefix + name)
    entries.append(indent + count_name)

    return begin + ",\n".join(entries) + "\n" + end


def generate_static_struct_array(struct_type, instance_name, entries_list):

    indent = " " * 4
    begin = "static %s %s[] = {\n" % (struct_type, instance_name)
    end = "};\n"

    entries = []
    for entry in entries_list:
        entries.append(indent + "{%s}" % (", ".join(entry)))
    entries.append("\n")

    return begin + ", \n".join(entries) + end


def stringify(value):
    value = value.replace("\n", "\\n")
    value = value.replace('"', '\\"')
    return "\"%s\"" % value


def floatify(value, positive_inf=True):
    if value is None:
        return "FLT_MAX" if positive_inf else "-FLT_MAX"
    return str(value)


def gettextify(annotated_value, comment=None):
    (line, _), value = annotated_value
    result = "N_(%s)" % stringify(value)
    result = "/*: ../%s:%d */ %s" % (_ORIG_FILE, line, result)
    if comment:
        assert isinstance(comment, str) or isinstance(comment, unicode)
        result = "/* %s */ %s" % (comment, result)
    return result


def boolify(value):
    return str("TRUE") if value else str("FALSE")


def tcomment(base_comment, addendum=None):
    comment = base_comment
    if addendum:
        comment = "{c} - {a}".format(c=comment, a=addendum[1])
    return comment


def tooltip_comment(name, name_type, addendum=None):
    comment = 'Tooltip for the "{n}" brush {t}'.format(
        n=name, t=name_type)
    return tcomment(comment, addendum)


def input_info_struct(i):
    name_comment = tcomment("Brush input", i.tcomment_name)
    _tooltip_comment = tooltip_comment(
        i.real_displayed_name, "input", i.tcomment_tooltip)
    return (
        stringify(i.real_id),
        floatify(i.hard_minimum, positive_inf=False),
        floatify(i.soft_minimum, positive_inf=False),
        floatify(i.normal),
        floatify(i.soft_maximum),
        floatify(i.hard_maximum),
        gettextify(i.displayed_name, name_comment),
        gettextify(i.tooltip, _tooltip_comment),
    )


def settings_info_struct(s):
    name_comment = tcomment("Brush setting", s.tcomment_name)
    _tooltip_comment = tooltip_comment(
        s.real_displayed_name, "setting", s.tcomment_tooltip)
    return (
        stringify(s.real_internal_name),
        gettextify(s.displayed_name, name_comment),
        boolify(s.constant),
        floatify(s.minimum, positive_inf=False),
        floatify(s.default),
        floatify(s.maximum),
        gettextify(s.tooltip, _tooltip_comment),
    )


def header_guard_name(file_name):
    alfa_num = "".join(map(lambda c: c if c.isalnum() else '_', file_name))
    return alfa_num.upper()


def header_guarded(file_name, header_content):
    guard_name = header_guard_name(file_name)
    guard = '#ifndef {guard}\n#define {guard}\n{content}\n#endif\n'
    return guard.format(guard=guard_name, content=header_content)


def generate_internal_settings_code():
    content = ''
    content += generate_static_struct_array(
        "MyPaintBrushSettingInfo",
        "settings_info_array",
        [settings_info_struct(i) for i in _SETTINGS],
    )
    content += "\n"
    content += generate_static_struct_array(
        "MyPaintBrushInputInfo",
        "inputs_info_array",
        [input_info_struct(i) for i in _INPUTS],
    )
    return content


def generate_public_settings_code():
    content = ''
    content += generate_enum(
        "MyPaintBrushInput",
        "MYPAINT_BRUSH_INPUT_",
        "MYPAINT_BRUSH_INPUTS_COUNT",
        enumerate([i.real_id.upper() for i in _INPUTS]),
    )
    content += '\n'
    content += generate_enum(
        "MyPaintBrushSetting",
        "MYPAINT_BRUSH_SETTING_",
        "MYPAINT_BRUSH_SETTINGS_COUNT",
        enumerate([i.real_internal_name.upper() for i in _SETTINGS]),
    )
    content += '\n'
    content += generate_enum(
        "MyPaintBrushState",
        "MYPAINT_BRUSH_STATE_",
        "MYPAINT_BRUSH_STATES_COUNT",
        enumerate([i.upper() for i in _STATES]),
    )
    content += '\n'
    return content


def generate_rust_indices():
    lines = [
        "// SPDX-License-Identifier: ISC",
        "// SPDX-FileCopyrightText: 2026 libmypaint contributors",
        "",
        "// Generated from brushsettings.json by generate.py --rust-indices.",
        "#![allow(dead_code)]",
    ]
    groups = (
        ("input", [i.real_id for i in _INPUTS]),
        ("setting", [i.real_internal_name for i in _SETTINGS]),
        ("state", _STATES),
    )
    for module, names in groups:
        lines += ["", f"pub(crate) mod {module} {{",
                  f"    pub(crate) const COUNT: usize = {len(names)};"]
        lines.extend(f"    pub(crate) const {name.upper()}: usize = {i};"
                     for i, name in enumerate(names))
        if module == "setting":
            lines += ["", "    #[rustfmt::skip]", "    pub(crate) const DEFAULTS: [f32; COUNT] = ["]
            defaults = [rust_f32(setting.default) for setting in _SETTINGS]
            for i in range(0, len(defaults), 11):
                lines.append("        " + ", ".join(defaults[i:i + 11]) + ",")
            lines.append("    ];")
        if module != "state":
            lines += ["", "    pub(crate) fn by_name(name: &[u8]) -> Option<usize> {",
                      "        match name {"]
            lines.extend(f"            b{stringify(name)} => Some({name.upper()}),"
                         for name in names)
            lines += ["            _ => None,", "        }", "    }"]
        lines.append("}")
    return "\n".join(lines)


def rust_c_string(value):
    assert "\0" not in value
    escapes = {'"': '\\"', '\\': '\\\\', '\n': '\\n', '\r': '\\r', '\t': '\\t'}
    escaped = []
    for char in value:
        if char in escapes:
            escaped.append(escapes[char])
        elif char.isprintable():
            escaped.append(char)
        else:
            escaped.append('\\u{%x}' % ord(char))
    return 'c"' + ''.join(escaped) + '"'


def rust_f32(value, positive=True):
    if value is None:
        return "f32::MAX" if positive else "f32::MIN"
    number = str(value)
    return number if "." in number or "e" in number else number + ".0"


def generate_rust_metadata():
    lines = [
        "// SPDX-License-Identifier: ISC",
        "// SPDX-FileCopyrightText: 2007-2012 Martin Renold <martinxyz@gmx.ch>",
        "// SPDX-FileCopyrightText: 2012-2020 MyPaint Development Team",
        "// SPDX-FileCopyrightText: 2026 libmypaint contributors",
        "",
        "// Generated from brushsettings.json by generate.py --rust-metadata.",
        "",
        "use super::{InputInfo, SettingInfo, input, setting};",
        "",
        f"pub(super) const SETTING_NAME_LIMIT: usize = {max(len(s.real_internal_name) for s in _SETTINGS) + 1};",
        f"pub(super) const INPUT_NAME_LIMIT: usize = {max(len(i.real_id) for i in _INPUTS) + 1};",
        "",
        "#[rustfmt::skip]",
        "pub(super) static SETTINGS: [SettingInfo; setting::COUNT] = [",
    ]
    for s in _SETTINGS:
        limits = ", ".join((rust_f32(s.minimum, False), rust_f32(s.default), rust_f32(s.maximum)))
        lines.extend((
            f"    SettingInfo::new({rust_c_string(s.real_internal_name)}, {rust_c_string(s.real_displayed_name)},",
            f"        {str(s.constant).lower()}, [{limits}],",
            f"        {rust_c_string(s.tooltip[1])}),",
        ))
    lines.extend(("];", "", "#[rustfmt::skip]",
                  "pub(super) static INPUTS: [InputInfo; input::COUNT] = ["))
    for i in _INPUTS:
        limits = ", ".join((rust_f32(i.hard_minimum, False), rust_f32(i.soft_minimum, False),
                            rust_f32(i.normal), rust_f32(i.soft_maximum), rust_f32(i.hard_maximum)))
        lines.extend((
            f"    InputInfo::new({rust_c_string(i.real_id)}, {rust_c_string(i.real_displayed_name)},",
            f"        [{limits}],",
            f"        {rust_c_string(i.tooltip[1])}),",
        ))
    lines.append("];")
    return "\n".join(lines)


if __name__ == '__main__':
    script = sys.argv[0]
    source = os.path.join(os.path.dirname(script), _ORIG_FILE)
    _init_globals_from_json(source)
    if sys.argv[1:] == ["--rust-indices"]:
        print(generate_rust_indices())
        sys.exit(0)
    if sys.argv[1:] == ["--rust-metadata"]:
        print(generate_rust_metadata())
        sys.exit(0)
    try:
        public_header_file, internal_header_file = sys.argv[1:]
    except Exception:
        msg = "usage: {} (PUBLICdotH INTERNALdotH | --rust-indices | --rust-metadata)".format(script)
        print(msg, file=sys.stderr)
        sys.exit(2)
    phf = public_header_file
    writefile(phf, header_guarded(phf, generate_public_settings_code()))
    ihf = internal_header_file
    writefile(ihf, header_guarded(ihf, generate_internal_settings_code()))
