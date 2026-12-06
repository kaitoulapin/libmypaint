// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2026 libmypaint contributors

// Generated from brushsettings.json by generate.py --rust-indices.
#![allow(dead_code)]

pub(crate) mod input {
    pub(crate) const COUNT: usize = 18;
    pub(crate) const PRESSURE: usize = 0;
    pub(crate) const RANDOM: usize = 1;
    pub(crate) const STROKE: usize = 2;
    pub(crate) const DIRECTION: usize = 3;
    pub(crate) const TILT_DECLINATION: usize = 4;
    pub(crate) const TILT_ASCENSION: usize = 5;
    pub(crate) const SPEED1: usize = 6;
    pub(crate) const SPEED2: usize = 7;
    pub(crate) const CUSTOM: usize = 8;
    pub(crate) const DIRECTION_ANGLE: usize = 9;
    pub(crate) const ATTACK_ANGLE: usize = 10;
    pub(crate) const TILT_DECLINATIONX: usize = 11;
    pub(crate) const TILT_DECLINATIONY: usize = 12;
    pub(crate) const GRIDMAP_X: usize = 13;
    pub(crate) const GRIDMAP_Y: usize = 14;
    pub(crate) const VIEWZOOM: usize = 15;
    pub(crate) const BRUSH_RADIUS: usize = 16;
    pub(crate) const BARREL_ROTATION: usize = 17;
}

pub(crate) mod setting {
    pub(crate) const COUNT: usize = 65;
    pub(crate) const OPAQUE: usize = 0;
    pub(crate) const OPAQUE_MULTIPLY: usize = 1;
    pub(crate) const OPAQUE_LINEARIZE: usize = 2;
    pub(crate) const RADIUS_LOGARITHMIC: usize = 3;
    pub(crate) const HARDNESS: usize = 4;
    pub(crate) const SOFTNESS: usize = 5;
    pub(crate) const ANTI_ALIASING: usize = 6;
    pub(crate) const DABS_PER_BASIC_RADIUS: usize = 7;
    pub(crate) const DABS_PER_ACTUAL_RADIUS: usize = 8;
    pub(crate) const DABS_PER_SECOND: usize = 9;
    pub(crate) const GRIDMAP_SCALE: usize = 10;
    pub(crate) const GRIDMAP_SCALE_X: usize = 11;
    pub(crate) const GRIDMAP_SCALE_Y: usize = 12;
    pub(crate) const RADIUS_BY_RANDOM: usize = 13;
    pub(crate) const SPEED1_SLOWNESS: usize = 14;
    pub(crate) const SPEED2_SLOWNESS: usize = 15;
    pub(crate) const SPEED1_GAMMA: usize = 16;
    pub(crate) const SPEED2_GAMMA: usize = 17;
    pub(crate) const OFFSET_BY_RANDOM: usize = 18;
    pub(crate) const OFFSET_Y: usize = 19;
    pub(crate) const OFFSET_X: usize = 20;
    pub(crate) const OFFSET_ANGLE: usize = 21;
    pub(crate) const OFFSET_ANGLE_ASC: usize = 22;
    pub(crate) const OFFSET_ANGLE_VIEW: usize = 23;
    pub(crate) const OFFSET_ANGLE_2: usize = 24;
    pub(crate) const OFFSET_ANGLE_2_ASC: usize = 25;
    pub(crate) const OFFSET_ANGLE_2_VIEW: usize = 26;
    pub(crate) const OFFSET_ANGLE_ADJ: usize = 27;
    pub(crate) const OFFSET_MULTIPLIER: usize = 28;
    pub(crate) const OFFSET_BY_SPEED: usize = 29;
    pub(crate) const OFFSET_BY_SPEED_SLOWNESS: usize = 30;
    pub(crate) const SLOW_TRACKING: usize = 31;
    pub(crate) const SLOW_TRACKING_PER_DAB: usize = 32;
    pub(crate) const TRACKING_NOISE: usize = 33;
    pub(crate) const COLOR_H: usize = 34;
    pub(crate) const COLOR_S: usize = 35;
    pub(crate) const COLOR_V: usize = 36;
    pub(crate) const RESTORE_COLOR: usize = 37;
    pub(crate) const CHANGE_COLOR_H: usize = 38;
    pub(crate) const CHANGE_COLOR_L: usize = 39;
    pub(crate) const CHANGE_COLOR_HSL_S: usize = 40;
    pub(crate) const CHANGE_COLOR_V: usize = 41;
    pub(crate) const CHANGE_COLOR_HSV_S: usize = 42;
    pub(crate) const SMUDGE: usize = 43;
    pub(crate) const PAINT_MODE: usize = 44;
    pub(crate) const SMUDGE_TRANSPARENCY: usize = 45;
    pub(crate) const SMUDGE_LENGTH: usize = 46;
    pub(crate) const SMUDGE_LENGTH_LOG: usize = 47;
    pub(crate) const SMUDGE_BUCKET: usize = 48;
    pub(crate) const SMUDGE_RADIUS_LOG: usize = 49;
    pub(crate) const ERASER: usize = 50;
    pub(crate) const STROKE_THRESHOLD: usize = 51;
    pub(crate) const STROKE_DURATION_LOGARITHMIC: usize = 52;
    pub(crate) const STROKE_HOLDTIME: usize = 53;
    pub(crate) const CUSTOM_INPUT: usize = 54;
    pub(crate) const CUSTOM_INPUT_SLOWNESS: usize = 55;
    pub(crate) const ELLIPTICAL_DAB_RATIO: usize = 56;
    pub(crate) const ELLIPTICAL_DAB_ANGLE: usize = 57;
    pub(crate) const DIRECTION_FILTER: usize = 58;
    pub(crate) const LOCK_ALPHA: usize = 59;
    pub(crate) const COLORIZE: usize = 60;
    pub(crate) const POSTERIZE: usize = 61;
    pub(crate) const POSTERIZE_NUM: usize = 62;
    pub(crate) const SNAP_TO_PIXEL: usize = 63;
    pub(crate) const PRESSURE_GAIN_LOG: usize = 64;
}

pub(crate) mod state {
    pub(crate) const COUNT: usize = 44;
    pub(crate) const X: usize = 0;
    pub(crate) const Y: usize = 1;
    pub(crate) const PRESSURE: usize = 2;
    pub(crate) const PARTIAL_DABS: usize = 3;
    pub(crate) const ACTUAL_RADIUS: usize = 4;
    pub(crate) const SMUDGE_RA: usize = 5;
    pub(crate) const SMUDGE_GA: usize = 6;
    pub(crate) const SMUDGE_BA: usize = 7;
    pub(crate) const SMUDGE_A: usize = 8;
    pub(crate) const LAST_GETCOLOR_R: usize = 9;
    pub(crate) const LAST_GETCOLOR_G: usize = 10;
    pub(crate) const LAST_GETCOLOR_B: usize = 11;
    pub(crate) const LAST_GETCOLOR_A: usize = 12;
    pub(crate) const LAST_GETCOLOR_RECENTNESS: usize = 13;
    pub(crate) const ACTUAL_X: usize = 14;
    pub(crate) const ACTUAL_Y: usize = 15;
    pub(crate) const NORM_DX_SLOW: usize = 16;
    pub(crate) const NORM_DY_SLOW: usize = 17;
    pub(crate) const NORM_SPEED1_SLOW: usize = 18;
    pub(crate) const NORM_SPEED2_SLOW: usize = 19;
    pub(crate) const STROKE: usize = 20;
    pub(crate) const STROKE_STARTED: usize = 21;
    pub(crate) const CUSTOM_INPUT: usize = 22;
    pub(crate) const RNG_SEED: usize = 23;
    pub(crate) const ACTUAL_ELLIPTICAL_DAB_RATIO: usize = 24;
    pub(crate) const ACTUAL_ELLIPTICAL_DAB_ANGLE: usize = 25;
    pub(crate) const DIRECTION_DX: usize = 26;
    pub(crate) const DIRECTION_DY: usize = 27;
    pub(crate) const DECLINATION: usize = 28;
    pub(crate) const ASCENSION: usize = 29;
    pub(crate) const VIEWZOOM: usize = 30;
    pub(crate) const VIEWROTATION: usize = 31;
    pub(crate) const DIRECTION_ANGLE_DX: usize = 32;
    pub(crate) const DIRECTION_ANGLE_DY: usize = 33;
    pub(crate) const ATTACK_ANGLE: usize = 34;
    pub(crate) const FLIP: usize = 35;
    pub(crate) const GRIDMAP_X: usize = 36;
    pub(crate) const GRIDMAP_Y: usize = 37;
    pub(crate) const DECLINATIONX: usize = 38;
    pub(crate) const DECLINATIONY: usize = 39;
    pub(crate) const DABS_PER_BASIC_RADIUS: usize = 40;
    pub(crate) const DABS_PER_ACTUAL_RADIUS: usize = 41;
    pub(crate) const DABS_PER_SECOND: usize = 42;
    pub(crate) const BARREL_ROTATION: usize = 43;
}
