// /* 
// This code is a Rust wrapper around Linux's epoll, which is used for efficient event-driven I/O — 
// perfect for handling many connections (like a web server) without using threads for each one. 
// - The epoll instance is like a notification system 
// - It doesn’t do I/O — it just watches for readiness: 
// */

// use std::os::unix::io::RawFd; // RawFd = raw file descriptor (an i32 under the hood). - Used to refer to sockets, pipes, etc. on Unix systems.
// use std::io; 

// const MAX_EVENTS: usize = 1024; // Maximum number of events to process at one time during epoll_wait()

// /// Wrapper around Linux epoll for event-driven I/O - epoll is like having a secretary who watches multiple doors and tells you when someone knocks
// pub struct EpollManager {
//     epoll_fd: RawFd,
// }

// impl EpollManager {
//     pub fn new() -> io::Result<Self> {
//         // Create epoll instance - like hiring the secretary
//         let epoll_fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) }; // epoll_create1() syscall to create an epoll instance - EPOLL_CLOEXEC: ensures the FD is closed if the process calls exec
        
//         // If syscall failed
//         if epoll_fd == -1 {
//             return Err(io::Error::last_os_error());
//         }

//         Ok(Self { epoll_fd })
//     }

//     /// Add a file descriptor to epoll for monitoring - This is like telling the secretary "watch this door for activity"
//     /// events: EPOLLIN (readable), EPOLLOUT (writable), etc.
//     pub fn add_fd(&self, fd: RawFd, events: u32) -> io::Result<()> {
//         let mut event = libc::epoll_event {
//             events: events as u32,
//             u64: fd as u64, // Store fd in the data field so we know which door had activity
//         };

//         let result = unsafe {
//             libc::epoll_ctl(self.epoll_fd, libc::EPOLL_CTL_ADD, fd, &mut event) // register this FD with the epoll instance.
//         };

//         // If syscall failed
//         if result == -1 {
//             Err(io::Error::last_os_error())
//         } else {
//             Ok(())
//         }
//     }

//     /// Remove a file descriptor from epoll - Like telling secretary "stop watching this door"
//     pub fn remove_fd(&self, fd: RawFd) -> io::Result<()> {
//         let result = unsafe {
//             libc::epoll_ctl(self.epoll_fd, libc::EPOLL_CTL_DEL, fd, std::ptr::null_mut())
//         };

//         if result == -1 {
//             Err(io::Error::last_os_error())
//         } else {
//             Ok(())
//         }
//     }

//     /// Wait for events on monitored file descriptors - Like asking secretary "what doors had activity?"
//     /// Returns vector of (fd, events) pairs that are ready
//     pub fn wait_for_events(&self, timeout_ms: i32) -> io::Result<Vec<(RawFd, u32)>> {
//         let mut events: [libc::epoll_event; MAX_EVENTS] = unsafe { std::mem::zeroed() }; // nitializes a block of memory with all bytes set to 0
        
//         // Wait for events - blocks until at least one event occurs or timeout
//         let num_events = unsafe {
//             libc::epoll_wait(
//                 self.epoll_fd,
//                 events.as_mut_ptr(),
//                 MAX_EVENTS as i32,
//                 timeout_ms,
//             )
//         };

//         // If syscall failed
//         if num_events == -1 {
//             return Err(io::Error::last_os_error());
//         }

//         // Convert the raw events into our nice Rust format Vec<(RawFd, u32)>
//         let mut ready_events = Vec::new();

//         for i in 0..num_events as usize {
//             let event = &events[i];
//             let fd = event.u64 as RawFd;
//             let event_mask = event.events; // What kind of event occurred (readable, writable, etc.)
//             ready_events.push((fd, event_mask));
//         }

//         Ok(ready_events)
//     }

//     pub fn get_epoll_fd(&self) -> RawFd {
//         self.epoll_fd
//     }
// }

// impl Drop for EpollManager {
//     fn drop(&mut self) {
//         // Clean up when EpollManager is destroyed - avoid resource leaks
//         unsafe {
//             libc::close(self.epoll_fd);
//         }
//     }
// }

// // Event constants for convenience
// pub const EPOLLIN: u32 = libc::EPOLLIN as u32;   // Data available for reading
// pub const EPOLLOUT: u32 = libc::EPOLLOUT as u32; // Ready for writing
// pub const EPOLLERR: u32 = libc::EPOLLERR as u32; // Error occurred
// pub const EPOLLHUP: u32 = libc::EPOLLHUP as u32; // Hang up happened