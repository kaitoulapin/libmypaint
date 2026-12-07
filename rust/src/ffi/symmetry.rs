// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Own the symmetry cache through the public C layout.

use super::geometry::Libm;
use crate::{
    brush::geometry::Math,
    surface::symmetry::{Kind, Symmetry, Transform},
};
use core::{
    alloc::Layout,
    ffi::{c_int, c_void},
    mem::MaybeUninit,
    ptr, slice,
};

unsafe extern "C" {
    fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
    fn allocation_failure_warning(count: c_int);
    fn mypaint_tiled_warn_symmetry(kind: c_int);
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct SymmetryState {
    pub(super) kind: c_int,
    center: [f32; 2],
    angle: f32,
    pub(super) lines: f32,
}

impl SymmetryState {
    pub(super) fn symmetry(self) -> Option<Symmetry> {
        Some(Symmetry {
            kind: Kind::from_raw(self.kind)?,
            angle: self.angle,
            lines: self.lines,
        })
    }
}

#[repr(C)]
pub struct SymmetryData {
    pub(super) current: SymmetryState,
    pending: SymmetryState,
    pending_changes: c_int,
    pub(super) active: c_int,
    pub(super) matrix_capacity: c_int,
    pub(super) matrices: *mut Transform,
}

impl SymmetryData {
    fn try_allocate(&mut self, count: c_int) -> bool {
        if count == 0 {
            unsafe { free(self.matrices.cast()) };
            self.matrices = ptr::null_mut();
            self.matrix_capacity = 0;
            return false;
        }
        if let Ok(layout) = Layout::array::<Transform>(count as usize) {
            let allocated = unsafe { realloc(self.matrices.cast(), layout.size()) };
            if !allocated.is_null() {
                self.matrices = allocated.cast();
                self.matrix_capacity = count;
                return true;
            }
        }
        unsafe { allocation_failure_warning(count) };
        self.matrix_capacity = 0;
        false
    }

    #[inline]
    pub(super) fn update(&mut self) {
        if self.pending_changes != 0 && self.current != self.pending {
            self.rebuild_matrices();
        }
    }

    #[inline(never)]
    fn rebuild_matrices(&mut self) {
        let Some(symmetry) = self.pending.symmetry() else {
            self.current = self.pending;
            unsafe { mypaint_tiled_warn_symmetry(self.current.kind) };
            return;
        };
        let required = symmetry.matrix_requirement();
        if self.matrix_capacity < required && !self.try_allocate(required) {
            return;
        }
        self.current = self.pending;
        if self.matrix_capacity > 0 && !self.matrices.is_null() {
            // Unused cache entries can contain uninitialized allocation bytes.
            let matrices = unsafe {
                slice::from_raw_parts_mut(
                    self.matrices.cast::<MaybeUninit<Transform>>(),
                    self.matrix_capacity as usize,
                )
            };
            symmetry.write_matrices(self.current.center, matrices, Libm::sin_cos);
        }
        self.pending_changes = 0;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn allocate_symmetry_matrices(
    data: *mut SymmetryData,
    count: c_int,
) -> c_int {
    c_int::from(unsafe { &mut *data }.try_allocate(count))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn symmetry_states_equal(
    a: *const SymmetryState,
    b: *const SymmetryState,
) -> c_int {
    c_int::from(unsafe { *a == *b })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn num_matrices_required(state: *const SymmetryState) -> c_int {
    unsafe { *state }
        .symmetry()
        .map_or(0, |symmetry| symmetry.matrix_requirement())
}

#[unsafe(no_mangle)]
pub extern "C" fn symmetry_state_default() -> SymmetryState {
    SymmetryState {
        kind: 0,
        center: [0.0; 2],
        angle: 0.0,
        lines: 2.0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_update_symmetry_state(data: *mut SymmetryData) {
    unsafe { &mut *data }.update();
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_default_symmetry_data() -> SymmetryData {
    let mut data = SymmetryData {
        current: SymmetryState {
            kind: -1,
            center: [0.0; 2],
            angle: 0.0,
            lines: 0.0,
        },
        pending: symmetry_state_default(),
        pending_changes: 1,
        active: 0,
        matrix_capacity: 0,
        matrices: ptr::null_mut(),
    };
    if data.try_allocate(16) {
        data.update();
    }
    data
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_symmetry_data_destroy(data: *mut SymmetryData) {
    unsafe { free((*data).matrices.cast()) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_symmetry_set_pending(
    data: *mut SymmetryData,
    active: c_int,
    center_x: f32,
    center_y: f32,
    angle: f32,
    kind: c_int,
    lines: c_int,
) {
    let data = unsafe { &mut *data };
    data.active = active;
    data.pending = SymmetryState {
        kind,
        center: [center_x, center_y],
        angle,
        lines: lines.max(2) as f32,
    };
    data.pending_changes = 1;
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_matrix_multiply(first: Transform, second: Transform) -> Transform {
    first.multiply(second)
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_transform_unit() -> Transform {
    Transform::IDENTITY
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_transform_rotate_cw(transform: Transform, angle: f32) -> Transform {
    transform.rotate(Libm::sin_cos(f64::from(angle)))
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_transform_rotate_ccw(transform: Transform, angle: f32) -> Transform {
    let (sin, cos) = Libm::sin_cos(f64::from(angle));
    transform.rotate((-sin, cos))
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_transform_reflect(transform: Transform, angle: f32) -> Transform {
    transform.reflect(Libm::sin_cos(f64::from(angle)))
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_transform_translate(transform: Transform, x: f32, y: f32) -> Transform {
    transform.translate([x, y])
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_transform_point(
    transform: *const Transform,
    x: f32,
    y: f32,
    x_out: *mut f32,
    y_out: *mut f32,
) {
    unsafe {
        x_out.write((&*transform).apply_axis(0, [x, y]));
        y_out.write((&*transform).apply_axis(1, [x, y]));
    }
}
