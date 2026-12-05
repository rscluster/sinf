use libc::c_void;

#[link(name = "objc", kind = "dylib")]
unsafe extern "C" {
    fn objc_autoreleasePoolPop(pool: *mut c_void);
    fn objc_autoreleasePoolPush() -> *mut c_void;
}

struct DrainPool {
    ctx: *mut c_void,
}

impl Drop for DrainPool {
    fn drop(&mut self) {
        // SAFETY: `ctx` was returned by the corresponding pool push call and has not been
        // manipulated since.
        unsafe { objc_autoreleasePoolPop(self.ctx) }
    }
}

/// Calls the provided closure in the context of a new autorelease pool that is drained before
/// returning.
pub(crate) fn with_autorelease<T, F: FnOnce() -> T>(call: F) -> T {
    // SAFETY: Creating a new pool is safe in any context.
    let _pool_ctx = DrainPool {
        ctx: unsafe { objc_autoreleasePoolPush() },
    };
    call()
    // The pool is drained here before returning.
}
