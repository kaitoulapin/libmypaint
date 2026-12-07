// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Dispatch callbacks on the caller-owned C surface. Only read fields needed
//! by the operation, and hold no Rust borrow while a callback runs.

use super::rectangle::Rectangles;
use core::{
    ffi::{c_char, c_int, c_void},
    mem::MaybeUninit,
    ptr,
};

pub(super) type GetColor = unsafe extern "C" fn(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
    paint: f32,
);

pub(super) type DrawDab = unsafe extern "C" fn(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    eraser_alpha: f32,
    ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_num: f32,
    paint: f32,
) -> c_int;

/// Mirrors the public `MyPaintSurface` in mypaint-surface.h. A C subclass
/// may embed this as a prefix and leave unused callbacks uninitialized.
#[repr(C)]
pub struct Surface {
    pub(super) draw_dab: Option<DrawDab>,
    pub(super) get_color: Option<GetColor>,
    pub(super) begin_atomic: Option<unsafe extern "C" fn(*mut Surface)>,
    pub(super) end_atomic: Option<unsafe extern "C" fn(*mut Surface, *mut Rectangles)>,
    pub(super) destroy: Option<unsafe extern "C" fn(*mut Surface)>,
    pub(super) save_png:
        Option<unsafe extern "C" fn(*mut Surface, *const c_char, c_int, c_int, c_int, c_int)>,
    refcount: c_int,
}

#[inline]
pub(super) unsafe fn draw_callback(surface: *mut c_void) -> *const Option<DrawDab> {
    unsafe { ptr::addr_of!((*surface.cast::<Surface>()).draw_dab) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_init(surface: *mut Surface) {
    unsafe { ptr::addr_of_mut!((*surface).refcount).write(1) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_ref(surface: *mut Surface) {
    unsafe { (*surface).refcount += 1 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_unref(surface: *mut Surface) {
    unsafe {
        (*surface).refcount -= 1;
        if (*surface).refcount == 0 {
            let destroy = (*surface).destroy;
            debug_assert!(destroy.is_some());
            destroy.unwrap_unchecked()(surface);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_draw_dab(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    eraser_alpha: f32,
    ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_num: f32,
    paint: f32,
) -> c_int {
    unsafe {
        let draw = draw_callback(surface).read();
        debug_assert!(draw.is_some());
        draw.unwrap_unchecked()(
            surface,
            x,
            y,
            radius,
            r,
            g,
            b,
            opacity,
            hardness,
            softness,
            eraser_alpha,
            ratio,
            angle,
            lock_alpha,
            colorize,
            posterize,
            posterize_num,
            paint,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_get_color(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    a: *mut f32,
    paint: f32,
) {
    unsafe {
        let get_color = (*surface.cast::<Surface>()).get_color;
        debug_assert!(get_color.is_some());
        get_color.unwrap_unchecked()(surface, x, y, radius, r, g, b, a, paint);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_get_alpha(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
) -> f32 {
    let mut rgba = MaybeUninit::<[f32; 4]>::uninit();
    let out = rgba.as_mut_ptr().cast::<f32>();
    unsafe {
        mypaint_surface_get_color(
            surface,
            x,
            y,
            radius,
            out,
            out.add(1),
            out.add(2),
            out.add(3),
            1.0,
        );
        out.add(3).read()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_save_png(
    surface: *mut Surface,
    path: *const c_char,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
) {
    if let Some(save) = unsafe { (*surface).save_png } {
        unsafe { save(surface, path, x, y, width, height) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_begin_atomic(surface: *mut Surface) {
    if let Some(begin) = unsafe { (*surface).begin_atomic } {
        unsafe { begin(surface) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_surface_end_atomic(surface: *mut Surface, roi: *mut Rectangles) {
    unsafe {
        let end = (*surface).end_atomic;
        debug_assert!(end.is_some());
        end.unwrap_unchecked()(surface, roi);
    }
}
