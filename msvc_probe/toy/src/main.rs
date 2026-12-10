// The toy's foreign `main`: calls the Crystal object's one entry, `toy_main_v1`, once, with a callback the Crystal
// side calls (from the thread crymbleui would run on). `--thread`: the call is made from a thread Rust spawned, not
// from the main thread (as a test harness calls). The last line is `TOY PASS` (exit 0) or `TOY FAIL` (exit 1).
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicU32, Ordering};

type Callback = extern "C" fn(c_int, *mut c_void) -> c_int;

unsafe extern "C" {
    fn toy_main_v1(
        argc: c_int,
        argv: *const *const c_char,
        callback: Callback,
        data: *mut c_void,
    ) -> c_int;
}

extern "C" fn callback(n: c_int, data: *mut c_void) -> c_int {
    // SAFETY: `data` is the `AtomicU32` that `call` passed and outlives the call it was passed to
    let calls = unsafe { &*(data as *const AtomicU32) };
    calls.fetch_add(1, Ordering::SeqCst);
    // a Rust panic unwinds and is caught inside a callback that Crystal frames called
    let caught = std::panic::catch_unwind(|| panic!("planned panic inside the callback")).is_err();
    println!(
        "rust: callback({n}) on {:?}, its planned panic {}",
        std::thread::current().id(),
        if caught { "caught" } else { "NOT caught" }
    );
    if caught { n + 1 } else { -1 }
}

fn call() -> (c_int, u32) {
    let calls = AtomicU32::new(0);
    let argv = [c"toy".as_ptr(), std::ptr::null()];
    println!(
        "rust: calling toy_main_v1 on {:?}",
        std::thread::current().id()
    );
    // SAFETY: argv is a null-terminated array of one C string that lives across the call; `callback` matches the
    // entry's signature; `data` points at `calls`, which outlives the call
    let r = unsafe {
        toy_main_v1(
            1,
            argv.as_ptr(),
            callback,
            &calls as *const AtomicU32 as *mut c_void,
        )
    };
    (r, calls.load(Ordering::SeqCst))
}

fn main() {
    std::panic::set_hook(Box::new(|info| println!("rust: panic hook: {info}")));
    let spawned = std::env::args().any(|a| a == "--thread");
    let (r, calls) = if spawned {
        std::thread::spawn(call).join().expect("the spawned thread")
    } else {
        call()
    };
    println!(
        "rust: toy_main_v1 returned {r} (42 = every check passed), the callback ran {calls} time(s)"
    );
    let pass = r == 42 && calls == 1;
    println!("TOY {}", if pass { "PASS" } else { "FAIL" });
    std::process::exit(if pass { 0 } else { 1 });
}
