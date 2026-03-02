//! Tint Filter の Rust 実装。
//!
//! C 版 (tint-filter.c) と同等の映像フィルタを Rust で実装する。
//! 元の映像に色味を乗算し、strength でブレンドする。

use std::ffi::c_void;
use std::os::raw::c_char;
use std::ptr;

use crate::ffi::{
    self, GsEffect, GsEparam, ObsData, ObsProperties, ObsSource, ObsSourceInfo, Vec4,
};

// ---------- フィルタデータ ----------

struct TintFilterData {
    context: *mut ObsSource,
    effect: *mut GsEffect,
    param_tint_color: *mut GsEparam,
    param_strength: *mut GsEparam,
    tint_color: Vec4,
    strength: f32,
}

// ---------- 内部実装 ----------

/// update のコア実装。create からも呼ばれるため、catch_ffi_panic の二重適用を避ける。
///
/// # Safety
///
/// `data` は有効な `TintFilterData` を指すポインタであること。
/// `settings` は OBS が渡す有効な `obs_data_t` ポインタであること。
unsafe fn update_impl(data: *mut c_void, settings: *mut ObsData) {
    let f = &mut *(data as *mut TintFilterData);

    let rgba = ffi::obs_data_get_int(settings, c"tint_color".as_ptr()) as u32;
    f.tint_color = Vec4::from_rgba(rgba);

    f.strength = ffi::obs_data_get_double(settings, c"strength".as_ptr()) as f32;
}

// ---------- コールバック ----------

/// フィルタ名を返す。OBS のフィルタ一覧に表示される。
unsafe extern "C" fn get_name(_type_data: *mut c_void) -> *const c_char {
    crate::catch_ffi_panic(c"get_name", c"TintFilterRustName".as_ptr(), || {
        // SAFETY: obs_module_text はロケール管理下の有効なポインタを返す。
        unsafe { crate::obs_module_text(c"TintFilterRustName".as_ptr()) }
    })
}

/// フィルタインスタンス生成。エフェクトファイルの読み込みとパラメータ取得を行う。
unsafe extern "C" fn create(settings: *mut ObsData, source: *mut ObsSource) -> *mut c_void {
    // SAFETY: OBS が settings, source として有効なポインタを渡すことを保証する。
    // グラフィックス操作は obs_enter/leave_graphics で囲む。
    // Box::into_raw で所有権を OBS に移譲し、destroy で回収する。
    crate::catch_ffi_panic(c"create", ptr::null_mut(), || unsafe {
        let mut data = Box::new(TintFilterData {
            context: source,
            effect: ptr::null_mut(),
            param_tint_color: ptr::null_mut(),
            param_strength: ptr::null_mut(),
            tint_color: Vec4 { ptr: [0.0; 4] },
            strength: 0.0,
        });

        // SAFETY: OBS グラフィックスコンテキスト内でエフェクトを読み込む。
        ffi::obs_enter_graphics();

        let path =
            ffi::obs_find_module_file(crate::current_module(), c"effects/tint.effect".as_ptr());
        if !path.is_null() {
            data.effect = ffi::gs_effect_create_from_file(path, ptr::null_mut());
            ffi::bfree(path as *mut c_void);
        }

        if !data.effect.is_null() {
            data.param_tint_color =
                ffi::gs_effect_get_param_by_name(data.effect, c"tint_color".as_ptr());
            data.param_strength =
                ffi::gs_effect_get_param_by_name(data.effect, c"strength".as_ptr());
        }

        ffi::obs_leave_graphics();

        // 初期設定を適用
        let raw = &mut *data as *mut TintFilterData as *mut c_void;
        update_impl(raw, settings);

        Box::into_raw(data) as *mut c_void
    })
}

/// フィルタインスタンス破棄。エフェクトを解放し、メモリを返却する。
unsafe extern "C" fn destroy(data: *mut c_void) {
    // SAFETY: data は create で Box::into_raw により生成されたポインタ。
    // Box::from_raw で所有権を回収し、グラフィックスリソースを解放後に drop する。
    crate::catch_ffi_panic(c"destroy", (), || unsafe {
        let f = Box::from_raw(data as *mut TintFilterData);

        // SAFETY: OBS グラフィックスコンテキスト内でエフェクトを解放する。
        ffi::obs_enter_graphics();
        if !f.effect.is_null() {
            ffi::gs_effect_destroy(f.effect);
        }
        ffi::obs_leave_graphics();

        // Box の drop でメモリ解放
    });
}

/// プロパティ変更時に呼ばれる。設定値をフィルタデータに反映する。
unsafe extern "C" fn update(data: *mut c_void, settings: *mut ObsData) {
    // SAFETY: data は create で生成した TintFilterData へのポインタ。
    // settings は OBS が渡す有効な obs_data_t ポインタ。
    crate::catch_ffi_panic(c"update", (), || unsafe {
        update_impl(data, settings);
    });
}

/// プロパティパネルの定義。色ピッカーと強度スライダーを追加する。
unsafe extern "C" fn get_properties(_data: *mut c_void) -> *mut ObsProperties {
    // SAFETY: OBS プロパティ API は有効なポインタを返す。
    // obs_module_text は有効な C 文字列を返す (catch_ffi_panic で保護済み)。
    crate::catch_ffi_panic(c"get_properties", ptr::null_mut(), || unsafe {
        let props = ffi::obs_properties_create();
        ffi::obs_properties_add_color(
            props,
            c"tint_color".as_ptr(),
            crate::obs_module_text(c"TintColor".as_ptr()),
        );
        ffi::obs_properties_add_float_slider(
            props,
            c"strength".as_ptr(),
            crate::obs_module_text(c"Strength".as_ptr()),
            0.0,
            1.0,
            0.01,
        );
        props
    })
}

/// 毎フレームの描画コールバック。エフェクトパラメータを設定し、フィルタ処理を実行する。
unsafe extern "C" fn video_render(data: *mut c_void, _effect: *mut GsEffect) {
    // SAFETY: data は create で生成した TintFilterData へのポインタ。
    // OBS の描画スレッドから呼ばれ、グラフィックスコンテキストは OBS が管理する。
    crate::catch_ffi_panic(c"video_render", (), || unsafe {
        let f = &mut *(data as *mut TintFilterData);

        if f.effect.is_null() {
            ffi::obs_source_skip_video_filter(f.context);
            return;
        }

        if !ffi::obs_source_process_filter_begin(
            f.context,
            ffi::GS_RGBA,
            ffi::OBS_ALLOW_DIRECT_RENDERING,
        ) {
            return;
        }

        // SAFETY: param_tint_color, param_strength は create 時に取得済みの有効なポインタ。
        ffi::gs_effect_set_vec4(f.param_tint_color, &f.tint_color);
        ffi::gs_effect_set_float(f.param_strength, f.strength);

        ffi::obs_source_process_filter_end(f.context, f.effect, 0, 0);
    });
}

// ---------- 登録 ----------

/// Tint Filter を OBS に登録する。obs_module_load から呼び出すこと。
pub fn register() {
    let info = ObsSourceInfo {
        id: c"tint_filter_rust".as_ptr(),
        type_: ffi::OBS_SOURCE_TYPE_FILTER,
        output_flags: ffi::OBS_SOURCE_VIDEO,
        get_name: Some(get_name),
        create: Some(create),
        destroy: Some(destroy),
        get_width: None,
        get_height: None,
        get_defaults: None,
        get_properties: Some(get_properties),
        update: Some(update),
        activate: None,
        deactivate: None,
        show: None,
        hide: None,
        video_tick: None,
        video_render: Some(video_render),
        filter_video: None,
        filter_audio: None,
        enum_active_sources: None,
        save: None,
        load: None,
        mouse_click: None,
        mouse_move: None,
        mouse_wheel: None,
        focus: None,
        key_click: None,
        filter_remove: None,
        type_data: ptr::null_mut(),
        free_type_data: None,
        audio_render: None,
        enum_all_sources: None,
        transition_start: None,
        transition_stop: None,
        get_defaults2: None,
        get_properties2: None,
        audio_mix: None,
        icon_type: 0, // OBS_ICON_TYPE_UNKNOWN
        media_play_pause: None,
        media_restart: None,
        media_stop: None,
        media_next: None,
        media_previous: None,
        media_get_duration: None,
        media_get_time: None,
        media_set_time: None,
        media_get_state: None,
        version: 0,
        unversioned_id: ptr::null(),
        missing_files: None,
        video_get_color_space: None,
        filter_add: None,
    };

    // SAFETY: info は obs_register_source_s が内容をコピーするため、ローカル変数で十分。
    unsafe {
        ffi::obs_register_source_s(&info, std::mem::size_of::<ObsSourceInfo>());
    }
}
