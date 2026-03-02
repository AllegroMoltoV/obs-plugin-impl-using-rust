mod ffi;
mod tint_filter;

use std::os::raw::c_char;
use std::panic::AssertUnwindSafe;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use ffi::{ObsModule, TextLookup};

// ---------- panic 捕捉ヘルパー ----------

/// FFI 境界を越える panic を捕捉し、ログに出力してデフォルト値を返す。
///
/// OBS コールバック内で Rust panic が発生した場合、FFI 境界を越えて
/// unwind すると未定義動作になる。本関数はそれを防止する。
pub(crate) fn catch_ffi_panic<F, R>(callback_name: &std::ffi::CStr, default: R, f: F) -> R
where
    F: FnOnce() -> R,
{
    match std::panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(val) => val,
        Err(_) => {
            // SAFETY: blog は OBS のスレッドセーフなログ関数。
            // callback_name は呼び出し元が渡す有効な CStr。
            unsafe {
                ffi::blog(
                    ffi::LOG_ERROR,
                    c"[sample-plugin-using-rust] panic caught in %s".as_ptr(),
                    callback_name.as_ptr(),
                );
            }
            default
        }
    }
}

// ---------- モジュールポインタ (OBS_DECLARE_MODULE 相当) ----------

static MODULE_PTR: AtomicPtr<ObsModule> = AtomicPtr::new(ptr::null_mut());
static LOCALE_LOOKUP: AtomicPtr<TextLookup> = AtomicPtr::new(ptr::null_mut());

pub(crate) fn current_module() -> *mut ObsModule {
    MODULE_PTR.load(Ordering::Acquire)
}

// ---------- OBS が要求するエクスポート関数 ----------

/// OBS がモジュールポインタを渡してくる。OBS_DECLARE_MODULE の obs_module_set_pointer に相当。
///
/// アトミック操作のみのため panic しない。catch_unwind 不要。
#[no_mangle]
pub extern "C" fn obs_module_set_pointer(module: *mut ObsModule) {
    MODULE_PTR.store(module, Ordering::Release);
}

/// OBS API バージョンを返す。OBS_DECLARE_MODULE の obs_module_ver に相当。
///
/// 定数を返すだけのため panic しない。catch_unwind 不要。
#[no_mangle]
pub extern "C" fn obs_module_ver() -> u32 {
    ffi::LIBOBS_API_VER
}

/// モジュールロード時に呼ばれる。true を返すとロード成功。
#[no_mangle]
pub extern "C" fn obs_module_load() -> bool {
    catch_ffi_panic(c"obs_module_load", false, || {
        tint_filter::register();

        // SAFETY: blog は OBS が提供するスレッドセーフなログ関数。
        unsafe {
            ffi::blog(
                ffi::LOG_INFO,
                c"[sample-plugin-using-rust] plugin loaded successfully".as_ptr(),
            );
        }
        true
    })
}

/// モジュールアンロード時に呼ばれる。
#[no_mangle]
pub extern "C" fn obs_module_unload() {
    catch_ffi_panic(c"obs_module_unload", (), || {
        // SAFETY: blog は OBS が提供するスレッドセーフなログ関数。
        unsafe {
            ffi::blog(
                ffi::LOG_INFO,
                c"[sample-plugin-using-rust] plugin unloaded".as_ptr(),
            );
        }

        let lookup = LOCALE_LOOKUP.swap(ptr::null_mut(), Ordering::AcqRel);
        if !lookup.is_null() {
            // SAFETY: lookup は obs_module_load_locale が返したポインタ。
            unsafe {
                ffi::text_lookup_destroy(lookup);
            }
        }
    });
}

// ---------- ロケール (OBS_MODULE_USE_DEFAULT_LOCALE 相当) ----------

/// OBS がロケール変更時に呼ぶ。
///
/// # Safety
///
/// `locale` は有効な null 終端 C 文字列を指すポインタであること。
#[no_mangle]
pub unsafe extern "C" fn obs_module_set_locale(locale: *const c_char) {
    catch_ffi_panic(c"obs_module_set_locale", (), || unsafe {
        let old = LOCALE_LOOKUP.load(Ordering::Acquire);
        if !old.is_null() {
            // SAFETY: old は obs_module_load_locale が返したポインタ。
            ffi::text_lookup_destroy(old);
        }

        // SAFETY: current_module() は OBS が obs_module_set_pointer で設定済み。
        let new_lookup = ffi::obs_module_load_locale(current_module(), c"en-US".as_ptr(), locale);
        LOCALE_LOOKUP.store(new_lookup, Ordering::Release);
    });
}

/// OBS がモジュール破棄時にロケールを解放する。
#[no_mangle]
pub extern "C" fn obs_module_free_locale() {
    catch_ffi_panic(c"obs_module_free_locale", (), || {
        let lookup = LOCALE_LOOKUP.swap(ptr::null_mut(), Ordering::AcqRel);
        if !lookup.is_null() {
            // SAFETY: lookup は obs_module_load_locale が返したポインタ。
            unsafe {
                ffi::text_lookup_destroy(lookup);
            }
        }
    });
}

// ---------- ヘルパー ----------

/// obs_module_text 相当。ロケールファイルからテキストを検索する。
///
/// # Safety
///
/// `lookup_string` は有効な null 終端 C 文字列を指すポインタであること。
#[no_mangle]
pub unsafe extern "C" fn obs_module_text(lookup_string: *const c_char) -> *const c_char {
    catch_ffi_panic(c"obs_module_text", lookup_string, || unsafe {
        let lookup = LOCALE_LOOKUP.load(Ordering::Acquire);
        if lookup.is_null() {
            return lookup_string;
        }

        let mut out: *const c_char = lookup_string;
        // SAFETY: lookup は有効なポインタ。lookup_string は呼び出し元が保証する有効な C 文字列。
        ffi::text_lookup_getstr(lookup, lookup_string, &mut out);
        out
    })
}

/// obs_current_module 相当。
///
/// アトミック操作のみのため panic しない。catch_unwind 不要。
#[no_mangle]
pub extern "C" fn obs_current_module() -> *mut ObsModule {
    current_module()
}
