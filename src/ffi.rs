//! OBS SDK に対する FFI 宣言。
//!
//! SAFETY: ここで宣言する型と関数は OBS C API のヘッダに対応する。
//! 呼び出し側は OBS のスレッド規約・所有権規約を遵守すること。

use std::ffi::c_void;
use std::os::raw::{c_char, c_int};

// ---------- opaque 型 ----------

/// obs_module_t (不透明ポインタ)
pub enum ObsModule {}

/// lookup_t / text_lookup (不透明ポインタ)
pub enum TextLookup {}

/// obs_source_t (不透明ポインタ)
pub enum ObsSource {}

/// obs_data_t (不透明ポインタ)
pub enum ObsData {}

/// obs_properties_t (不透明ポインタ)
pub enum ObsProperties {}

/// obs_property_t (不透明ポインタ)
pub enum ObsProperty {}

/// gs_effect_t (不透明ポインタ)
pub enum GsEffect {}

/// gs_eparam_t (不透明ポインタ)
pub enum GsEparam {}

// ---------- 定数: ログレベル ----------

pub const LOG_ERROR: c_int = 100;
pub const LOG_INFO: c_int = 300;

// ---------- 定数: API バージョン ----------

/// LIBOBS_API_VER = MAKE_SEMANTIC_VERSION(31, 1, 1)
pub const LIBOBS_API_VER: u32 = (31 << 24) | (1 << 16) | 1;

// ---------- 定数: ソースタイプ ----------

pub const OBS_SOURCE_TYPE_FILTER: c_int = 1;

// ---------- 定数: ソースフラグ ----------

pub const OBS_SOURCE_VIDEO: u32 = 1 << 0;

// ---------- 定数: gs_color_format ----------

pub const GS_RGBA: c_int = 3;

// ---------- 定数: obs_allow_direct_render ----------

pub const OBS_ALLOW_DIRECT_RENDERING: c_int = 1;

// ---------- Vec4 ----------

/// OBS の struct vec4 に対応。__m128 メンバがあるため 16 バイトアライメント。
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Vec4 {
    pub ptr: [f32; 4],
}

impl Vec4 {
    /// C の vec4_from_rgba (インライン関数) の Rust 再実装。
    /// RGBA u32 の各バイトを 0.0–1.0 の float に変換する。
    pub fn from_rgba(rgba: u32) -> Self {
        let u = rgba.to_ne_bytes();
        Vec4 {
            ptr: [
                u[0] as f32 / 255.0,
                u[1] as f32 / 255.0,
                u[2] as f32 / 255.0,
                u[3] as f32 / 255.0,
            ],
        }
    }
}

// ---------- obs_source_info ----------

/// 未使用コールバックフィールドの型エイリアス。
/// Option<fn pointer> はポインタサイズであり、None は null ポインタとなる。
type Cb = Option<unsafe extern "C" fn()>;

/// obs_source_info 構造体 (obs-source.h)。
/// obs_register_source_s に渡すため、C 側とフィールド順・サイズが完全に一致する必要がある。
#[repr(C)]
pub struct ObsSourceInfo {
    // --- Required ---
    pub id: *const c_char,
    pub type_: c_int,
    pub output_flags: u32,
    pub get_name: Option<unsafe extern "C" fn(type_data: *mut c_void) -> *const c_char>,
    pub create:
        Option<unsafe extern "C" fn(settings: *mut ObsData, source: *mut ObsSource) -> *mut c_void>,
    pub destroy: Option<unsafe extern "C" fn(data: *mut c_void)>,
    pub get_width: Cb,
    pub get_height: Cb,
    // --- Optional ---
    pub get_defaults: Cb,
    pub get_properties: Option<unsafe extern "C" fn(data: *mut c_void) -> *mut ObsProperties>,
    pub update: Option<unsafe extern "C" fn(data: *mut c_void, settings: *mut ObsData)>,
    pub activate: Cb,
    pub deactivate: Cb,
    pub show: Cb,
    pub hide: Cb,
    pub video_tick: Cb,
    pub video_render: Option<unsafe extern "C" fn(data: *mut c_void, effect: *mut GsEffect)>,
    pub filter_video: Cb,
    pub filter_audio: Cb,
    pub enum_active_sources: Cb,
    pub save: Cb,
    pub load: Cb,
    pub mouse_click: Cb,
    pub mouse_move: Cb,
    pub mouse_wheel: Cb,
    pub focus: Cb,
    pub key_click: Cb,
    pub filter_remove: Cb,
    pub type_data: *mut c_void,
    pub free_type_data: Cb,
    pub audio_render: Cb,
    pub enum_all_sources: Cb,
    pub transition_start: Cb,
    pub transition_stop: Cb,
    pub get_defaults2: Cb,
    pub get_properties2: Cb,
    pub audio_mix: Cb,
    pub icon_type: c_int,
    pub media_play_pause: Cb,
    pub media_restart: Cb,
    pub media_stop: Cb,
    pub media_next: Cb,
    pub media_previous: Cb,
    pub media_get_duration: Cb,
    pub media_get_time: Cb,
    pub media_set_time: Cb,
    pub media_get_state: Cb,
    pub version: u32,
    pub unversioned_id: *const c_char,
    pub missing_files: Cb,
    pub video_get_color_space: Cb,
    pub filter_add: Cb,
}

/// コンパイル時サイズ検証: x64 での obs_source_info は 408 バイト。
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<ObsSourceInfo>() == 408);

// ---------- libobs 関数 ----------

extern "C" {
    // ログ
    pub fn blog(log_level: c_int, format: *const c_char, ...);

    // ロケール
    pub fn obs_module_load_locale(
        module: *mut ObsModule,
        default_locale: *const c_char,
        locale: *const c_char,
    ) -> *mut TextLookup;
    pub fn text_lookup_destroy(lookup: *mut TextLookup);
    pub fn text_lookup_getstr(
        lookup: *mut TextLookup,
        lookup_val: *const c_char,
        out: *mut *const c_char,
    ) -> bool;

    // モジュールファイルパス
    pub fn obs_find_module_file(module: *mut ObsModule, file: *const c_char) -> *mut c_char;

    // メモリ解放 (OBS 側で確保したメモリ用)
    pub fn bfree(ptr: *mut c_void);

    // ソース登録
    pub fn obs_register_source_s(info: *const ObsSourceInfo, size: usize);

    // フィルタ描画
    pub fn obs_source_process_filter_begin(
        filter: *mut ObsSource,
        format: c_int,
        allow_direct: c_int,
    ) -> bool;
    pub fn obs_source_process_filter_end(
        filter: *mut ObsSource,
        effect: *mut GsEffect,
        width: u32,
        height: u32,
    );
    pub fn obs_source_skip_video_filter(filter: *mut ObsSource);

    // グラフィックスコンテキスト
    pub fn obs_enter_graphics();
    pub fn obs_leave_graphics();

    // エフェクト
    pub fn gs_effect_create_from_file(
        file: *const c_char,
        error_string: *mut *mut c_char,
    ) -> *mut GsEffect;
    pub fn gs_effect_destroy(effect: *mut GsEffect);
    pub fn gs_effect_get_param_by_name(
        effect: *const GsEffect,
        name: *const c_char,
    ) -> *mut GsEparam;
    pub fn gs_effect_set_vec4(param: *mut GsEparam, val: *const Vec4);
    pub fn gs_effect_set_float(param: *mut GsEparam, val: f32);

    // プロパティ
    pub fn obs_properties_create() -> *mut ObsProperties;
    pub fn obs_properties_add_color(
        props: *mut ObsProperties,
        name: *const c_char,
        description: *const c_char,
    ) -> *mut ObsProperty;
    pub fn obs_properties_add_float_slider(
        props: *mut ObsProperties,
        name: *const c_char,
        description: *const c_char,
        min: f64,
        max: f64,
        step: f64,
    ) -> *mut ObsProperty;

    // データ
    pub fn obs_data_get_int(data: *mut ObsData, name: *const c_char) -> i64;
    pub fn obs_data_get_double(data: *mut ObsData, name: *const c_char) -> f64;
}
