// Izolowany test limitu commit. Nie dotyka stron fizycznych ani danych użytkownika.
use std::{ffi::c_void,ptr::{null,null_mut}};
#[link(name="kernel32")]
unsafe extern "system" {
    fn OpenJobObjectW(access:u32,inherit:i32,name:*const u16)->*mut c_void;
    fn AssignProcessToJobObject(job:*mut c_void,process:*mut c_void)->i32;
    fn GetCurrentProcess()->*mut c_void;
    fn GetLastError()->u32;
    fn VirtualAlloc(address:*mut c_void,size:usize,kind:u32,protect:u32)->*mut c_void;
    fn VirtualFree(address:*mut c_void,size:usize,kind:u32)->i32;
    fn CloseHandle(handle:*mut c_void)->i32;
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let name:Vec<u16>=args[1].encode_utf16().chain(Some(0)).collect();
    let bytes=args.get(2).and_then(|s|s.parse::<usize>().ok()).unwrap_or(512)*1048576;
    unsafe {
        let job=OpenJobObjectW(1|4,0,name.as_ptr());
        if job.is_null() || AssignProcessToJobObject(job,GetCurrentProcess())==0 {eprintln!("job error {}",GetLastError());std::process::exit(2)}
        let allocation=VirtualAlloc(null_mut(),bytes,0x3000,4);
        let error=if allocation.is_null(){GetLastError()}else{0};
        println!("{{\"allocated\":{},\"bytes\":{},\"error\":{}}}",!allocation.is_null(),bytes,error);
        if !allocation.is_null(){VirtualFree(allocation,0,0x8000);}
        CloseHandle(job);let _=null::<u8>();
    }
}
