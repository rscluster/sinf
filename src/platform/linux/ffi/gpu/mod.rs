macro_rules! load_sym {
    ($lib_handle:ident, $sym_name:literal, $cast_into:ty $(,)?) => {{
        let sym_name = $sym_name;
        let sym = libc::dlsym($lib_handle, sym_name.as_ptr());
        if sym.is_null() {
            sinf_debug!("Failed to find symbol: {sym_name:?}");
            None
        } else {
            Some(std::mem::transmute::<*mut ::core::ffi::c_void, $cast_into>(
                sym,
            ))
        }
    }};
}

pub(crate) mod nvidia;
pub(crate) mod vulkan;
