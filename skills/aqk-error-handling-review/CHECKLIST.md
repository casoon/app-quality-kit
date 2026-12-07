# aqk-error-handling-review Checklist

- [ ] `err-01` Validation errors point directly to the offending field with actionable guidance
- [ ] `err-02` Backend or IPC failures show human-readable messages instead of raw stack traces
- [ ] `err-03` Offline or timeout states allow safe retry without losing user input
- [ ] `err-04` `real-backend` Invalid file uploads or malformed imports fail safely with clear explanation
- [ ] `err-05` Application remains responsive and recoverable after any error condition
- [ ] `err-06` `real-backend` Error texts produced by the real backend are human-readable and tied to the cause
