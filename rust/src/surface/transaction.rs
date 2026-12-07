// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Bounding-box storage sizing for a drawing transaction.

#[inline]
pub(crate) fn expanded_box_capacity(lines: f32, snowflake: bool, current: i32) -> Option<i32> {
    let desired = lines * if snowflake { 2.0 } else { 1.0 };
    // Capacity is integral, so truncating a positive estimate can only
    // request growth when it reaches the following integer.
    if f64::from(desired) >= f64::from(current) + 1.0 {
        (desired as i32).checked_add(10)
    } else {
        None
    }
}
