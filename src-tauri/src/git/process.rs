//! Supervision of one Git process and every process it starts.
//!
//! Killing only the `git` process is not enough: Git runs filters and helpers
//! as child processes, and on Windows the `git.exe` found on `PATH` is a
//! launcher that starts the real Git as a separate process. Whenever a call
//! ends, normally or stopped (timeout, output too large), every process Git
//! left behind is terminated, and the `git` process is reaped before the
//! caller can start another command.
//!
//! - Unix: Git starts in its own process group, which is killed as a whole.
//!   The group is always signalled before the `git` process is reaped, so its
//!   ID cannot have been reused by an unrelated process. After a normal exit,
//!   `waitid` with `WNOWAIT` sees that Git has ended while leaving it a zombie,
//!   which keeps that ID reserved until the group is killed. A process that
//!   leaves the group (`setsid`, as daemons do) is out of reach.
//! - Windows: Git starts suspended, joins a Job Object that kills every member
//!   when it is closed, and only then is allowed to run. If the job cannot be
//!   set up, the process is killed and the call fails. The job is terminated
//!   as soon as Git has ended, and closed when the call returns.

use std::io;
use std::process::{Child, Command, ExitStatus};

pub(crate) struct Supervised {
    child: Child,
    #[cfg(windows)]
    job: windows::Job,
}

impl Supervised {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
            Ok(Self {
                child: command.spawn()?,
            })
        }
        #[cfg(windows)]
        {
            let (child, job) = windows::spawn_in_job(command)?;
            Ok(Self { child, job })
        }
    }

    pub(crate) fn child(&mut self) -> &mut Child {
        &mut self.child
    }

    /// Git's exit status once it has ended, after every process it left
    /// behind has been killed; `None` while Git is still running. Reaps Git:
    /// call [`Self::terminate`] only while this returned `None`.
    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        #[cfg(unix)]
        {
            if !unix::has_ended(self.child.id())? {
                return Ok(None);
            }
            // Git is a zombie until the `wait` below: the group ID is still
            // reserved, so only what Git left behind can receive the signal.
            self.kill_group();
            self.child.wait().map(Some)
        }
        #[cfg(windows)]
        {
            let status = self.child.try_wait()?;
            if status.is_some() {
                self.job.terminate();
            }
            Ok(status)
        }
    }

    /// Kills Git and everything it started, then reaps Git. Never call this
    /// after the `git` process was reaped (by [`Self::try_wait`]).
    pub(crate) fn terminate(&mut self) {
        #[cfg(unix)]
        self.kill_group();
        #[cfg(windows)]
        self.job.terminate();
        // Covers the case where the group or job could not be signalled.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    #[cfg(unix)]
    fn kill_group(&self) {
        if let Ok(group) = libc::pid_t::try_from(self.child.id()) {
            // SAFETY: plain system call. `git` has not been reaped yet, so its
            // process ID (which is also the group ID) is still reserved.
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::io;

    // `si_code` values of a child that has ended (<sys/signal.h>): the same on
    // Linux and macOS, where the libc crate does not define them.
    #[cfg(target_os = "linux")]
    use libc::{CLD_DUMPED, CLD_EXITED, CLD_KILLED};
    #[cfg(not(target_os = "linux"))]
    const CLD_EXITED: libc::c_int = 1;
    #[cfg(not(target_os = "linux"))]
    const CLD_KILLED: libc::c_int = 2;
    #[cfg(not(target_os = "linux"))]
    const CLD_DUMPED: libc::c_int = 3;

    /// Whether the child process `pid` has ended, without reaping it.
    pub(super) fn has_ended(pid: u32) -> io::Result<bool> {
        let pid: libc::id_t = pid;
        loop {
            // SAFETY: an all-zero siginfo_t is a valid value. With WNOHANG,
            // `waitid` leaves `si_pid` at zero while the child is running.
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            // SAFETY: `info` is a valid, writable siginfo_t. WNOWAIT leaves the
            // child waitable, so `Child::wait` still reaps it afterwards.
            let result = unsafe {
                libc::waitid(
                    libc::P_PID,
                    pid,
                    &mut info,
                    libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
                )
            };
            if result == -1 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            // SAFETY: `info` was filled by `waitid`, or left zeroed.
            let reported = unsafe { info.si_pid() } != 0;
            // macOS may report a stopped child despite WEXITED: only a child
            // that has ended counts.
            return Ok(reported && matches!(info.si_code, CLD_EXITED | CLD_KILLED | CLD_DUMPED));
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::io;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME,
    };

    /// A Job Object that kills its processes when the handle is closed.
    pub(super) struct Job(HANDLE);

    // SAFETY: a job handle can be used and closed from any thread.
    unsafe impl Send for Job {}

    impl Job {
        fn new() -> io::Result<Self> {
            // SAFETY: documented call with null (default) security attributes
            // and no name; the handle is owned by the returned value.
            let handle = unsafe { CreateJobObjectW(null(), null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            // SAFETY: an all-zero JOBOBJECT_EXTENDED_LIMIT_INFORMATION is valid.
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the pointer and size describe `limits`, which outlives the call.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if set == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        pub(super) fn terminate(&self) {
            // SAFETY: the handle is valid for the lifetime of `self`.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is owned and closed exactly once. Closing it
            // kills any process still in the job (KILL_ON_JOB_CLOSE).
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    pub(super) fn spawn_in_job(command: &mut Command) -> io::Result<(Child, Job)> {
        command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        match supervise(&child) {
            Ok(job) => Ok((child, job)),
            Err(error) => {
                // The process never ran: it is still suspended.
                let _ = child.kill();
                let _ = child.wait();
                Err(error)
            }
        }
    }

    fn supervise(child: &Child) -> io::Result<Job> {
        let job = Job::new()?;
        // SAFETY: both handles are valid; the process handle is borrowed from `child`.
        let assigned = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) };
        if assigned == 0 {
            return Err(io::Error::last_os_error());
        }
        resume_main_thread(child.id())?;
        Ok(job)
    }

    /// A process created with CREATE_SUSPENDED has a single, suspended thread.
    fn resume_main_thread(process_id: u32) -> io::Result<()> {
        // SAFETY: documented call; the snapshot handle is closed below.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: an all-zero THREADENTRY32 with its size set is valid input.
        let mut entry: THREADENTRY32 = unsafe { zeroed() };
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut result = Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the main thread of Git was not found",
        ));
        // SAFETY: `snapshot` is valid and `entry` is a properly sized buffer.
        let mut found = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while found {
            if entry.th32OwnerProcessID == process_id {
                // SAFETY: documented calls; the thread handle is closed below.
                unsafe {
                    let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    result = if thread.is_null() {
                        Err(io::Error::last_os_error())
                    } else if ResumeThread(thread) == u32::MAX {
                        let error = io::Error::last_os_error();
                        CloseHandle(thread);
                        Err(error)
                    } else {
                        CloseHandle(thread);
                        Ok(())
                    };
                }
                break;
            }
            // SAFETY: same as `Thread32First`.
            found = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        // SAFETY: the snapshot handle is owned and closed exactly once.
        unsafe {
            CloseHandle(snapshot);
        }
        result
    }
}
