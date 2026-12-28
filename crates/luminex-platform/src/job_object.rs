//! Windows Job Object wrapper for killing an entire subprocess tree on timeout or drop.

use crate::PlatformResult;

#[cfg(target_os = "windows")]
pub struct KillOnCloseJob {
    handle: windows::Win32::Foundation::HANDLE,
}

#[cfg(target_os = "windows")]
// SAFETY: A Win32 Job Object handle is process-wide kernel state and is safe to move across
// threads; it is closed once in Drop and never mutated concurrently.
unsafe impl Send for KillOnCloseJob {}

#[cfg(target_os = "windows")]
impl KillOnCloseJob {
    /// Creates an anonymous Windows Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
    pub fn new() -> PlatformResult<Self> {
        use crate::PlatformError;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        // SAFETY: Passing None for security attributes and name creates an anonymous job object
        // owned by this process; the returned handle is closed on error or in Drop.
        let handle = unsafe { CreateJobObjectW(None, None) }.map_err(|e| PlatformError::Win32 {
            code: e.code().0 as u32,
            message: format!("CreateJobObjectW failed: {}", e),
        })?;

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let info_len =
            u32::try_from(std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0);

        // SAFETY: `handle` is an open job object handle, `info` is a valid initialized
        // JOBOBJECT_EXTENDED_LIMIT_INFORMATION, and `info_len` matches its exact byte size.
        let set_res = unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(info).cast(),
                info_len,
            )
        };
        if let Err(e) = set_res {
            // SAFETY: `handle` was opened above and is not stored when returning Err.
            let _ = unsafe { CloseHandle(handle) };
            return Err(PlatformError::Win32 {
                code: e.code().0 as u32,
                message: format!("SetInformationJobObject failed: {}", e),
            });
        }

        Ok(Self { handle })
    }

    /// Assigns a running child process (by PID) to this job object so all of its descendants are
    /// terminated immediately when this job object is dropped.
    pub fn assign_pid(&self, pid: u32) -> PlatformResult<()> {
        use crate::PlatformError;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::JobObjects::AssignProcessToJobObject;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };

        // SAFETY: OpenProcess takes plain integer arguments and returns an owned process handle
        // closed immediately below.
        let proc_handle = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) }
            .map_err(|e| PlatformError::Win32 {
                code: e.code().0 as u32,
                message: format!("OpenProcess for job assignment failed: {}", e),
            })?;

        // SAFETY: Both `self.handle` (job) and `proc_handle` (process) are valid open handles.
        let assign_res = unsafe { AssignProcessToJobObject(self.handle, proc_handle) };
        // SAFETY: `proc_handle` was opened above and is closed exactly once here.
        let _ = unsafe { CloseHandle(proc_handle) };

        assign_res.map_err(|e| PlatformError::Win32 {
            code: e.code().0 as u32,
            message: format!("AssignProcessToJobObject failed: {}", e),
        })
    }
}

#[cfg(target_os = "windows")]
impl Drop for KillOnCloseJob {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        // SAFETY: `self.handle` is owned exclusively by this struct and closed once on drop,
        // terminating all processes assigned to the job.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(not(target_os = "windows"))]
pub struct KillOnCloseJob;

#[cfg(not(target_os = "windows"))]
impl KillOnCloseJob {
    pub fn new() -> PlatformResult<Self> {
        Ok(Self)
    }

    pub fn assign_pid(&self, _pid: u32) -> PlatformResult<()> {
        Ok(())
    }
}
