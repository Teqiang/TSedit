#define WIN32_LEAN_AND_MEAN
#include <windows.h>

/*
 * Compatibility thunks so binaries compiled with modern MSVC / Rust toolchains
 * run cleanly on Windows 7 SP1, Windows 10, and Windows 11 while using native
 * OS APIs whenever present at runtime.
 */

static HMODULE load_sys_dll(const wchar_t* name) {
    HMODULE mod = GetModuleHandleW(name);
    if (mod) {
        return mod;
    }
    wchar_t path[MAX_PATH + 64];
    UINT len = GetSystemDirectoryW(path, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) {
        return LoadLibraryW(name);
    }
    if (path[len - 1] != L'\\') {
        path[len++] = L'\\';
    }
    size_t i = 0;
    while (name[i] != L'\0' && len + i + 1 < MAX_PATH + 64) {
        path[len + i] = name[i];
        i++;
    }
    path[len + i] = L'\0';
    return LoadLibraryW(path);
}

/* --- GetSystemTimePreciseAsFileTime (Win8+ -> GetSystemTimeAsFileTime on Win7) --- */
typedef VOID (WINAPI *PFN_GSTPAFT)(LPFILETIME);
static PFN_GSTPAFT g_pfn_gstpaft = NULL;
static INIT_ONCE g_init_gstpaft = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK init_gstpaft(PINIT_ONCE once, PVOID param, PVOID* ctx) {
    (void)once; (void)param; (void)ctx;
    HMODULE k32 = GetModuleHandleW(L"kernel32.dll");
    PFN_GSTPAFT fn = k32 ? (PFN_GSTPAFT)GetProcAddress(k32, "GetSystemTimePreciseAsFileTime") : NULL;
    g_pfn_gstpaft = fn ? fn : (PFN_GSTPAFT)GetSystemTimeAsFileTime;
    return TRUE;
}

static VOID WINAPI tsedit_GetSystemTimePreciseAsFileTime(LPFILETIME lpSystemTimeAsFileTime) {
    InitOnceExecuteOnce(&g_init_gstpaft, init_gstpaft, NULL, NULL);
    g_pfn_gstpaft(lpSystemTimeAsFileTime);
}

/* --- ProcessPrng (Win8+ bcryptprimitives -> BCryptGenRandom in bcrypt.dll on Win7) --- */
typedef BOOL (WINAPI *PFN_PROCESSPRNG)(PBYTE, SIZE_T);
typedef LONG (WINAPI *PFN_BCRYPTGENRANDOM)(PVOID, PUCHAR, ULONG, ULONG);

static PFN_PROCESSPRNG g_pfn_process_prng = NULL;
static PFN_BCRYPTGENRANDOM g_pfn_bcrypt_gen_random = NULL;
static INIT_ONCE g_init_prng = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK init_prng(PINIT_ONCE once, PVOID param, PVOID* ctx) {
    (void)once; (void)param; (void)ctx;
    HMODULE prim = load_sys_dll(L"bcryptprimitives.dll");
    if (prim) {
        g_pfn_process_prng = (PFN_PROCESSPRNG)GetProcAddress(prim, "ProcessPrng");
    }
    if (!g_pfn_process_prng) {
        HMODULE bcrypt = load_sys_dll(L"bcrypt.dll");
        if (bcrypt) {
            g_pfn_bcrypt_gen_random = (PFN_BCRYPTGENRANDOM)GetProcAddress(bcrypt, "BCryptGenRandom");
        }
    }
    return TRUE;
}

static BOOL WINAPI tsedit_ProcessPrng(PBYTE pbData, SIZE_T cbData) {
    InitOnceExecuteOnce(&g_init_prng, init_prng, NULL, NULL);
    if (g_pfn_process_prng) {
        return g_pfn_process_prng(pbData, cbData);
    }
    if (!g_pfn_bcrypt_gen_random) {
        SetLastError(ERROR_CALL_NOT_IMPLEMENTED);
        return FALSE;
    }
    SIZE_T off = 0;
    while (off < cbData) {
        SIZE_T rem = cbData - off;
        ULONG chunk = rem > 0x7FFFFFFFUL ? 0x7FFFFFFFUL : (ULONG)rem;
        /* BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x00000002 */
        if (g_pfn_bcrypt_gen_random(NULL, (PUCHAR)(pbData + off), chunk, 0x00000002UL) < 0) {
            return FALSE;
        }
        off += chunk;
    }
    return TRUE;
}

/* --- WaitOnAddress / WakeByAddressSingle / WakeByAddressAll (Win8+ -> SRWLOCK+CV on Win7) --- */
typedef BOOL (WINAPI *PFN_WAITONADDR)(volatile VOID*, PVOID, SIZE_T, DWORD);
typedef VOID (WINAPI *PFN_WAKEONE)(PVOID);
typedef VOID (WINAPI *PFN_WAKEALL)(PVOID);

static PFN_WAITONADDR g_pfn_wait_on_addr = NULL;
static PFN_WAKEONE g_pfn_wake_single = NULL;
static PFN_WAKEALL g_pfn_wake_all = NULL;

#define WIN7_SYNCH_BUCKETS 64
typedef struct {
    SRWLOCK lock;
    CONDITION_VARIABLE cv;
} Win7SynchBucket;

static Win7SynchBucket g_synch_buckets[WIN7_SYNCH_BUCKETS];
static INIT_ONCE g_init_synch = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK init_synch(PINIT_ONCE once, PVOID param, PVOID* ctx) {
    (void)once; (void)param; (void)ctx;
    for (int i = 0; i < WIN7_SYNCH_BUCKETS; i++) {
        InitializeSRWLock(&g_synch_buckets[i].lock);
        InitializeConditionVariable(&g_synch_buckets[i].cv);
    }
    HMODULE synch = load_sys_dll(L"api-ms-win-core-synch-l1-2-0.dll");
    if (!synch) {
        synch = GetModuleHandleW(L"kernel32.dll");
    }
    if (synch) {
        PFN_WAITONADDR w = (PFN_WAITONADDR)GetProcAddress(synch, "WaitOnAddress");
        PFN_WAKEONE ws = (PFN_WAKEONE)GetProcAddress(synch, "WakeByAddressSingle");
        PFN_WAKEALL wa = (PFN_WAKEALL)GetProcAddress(synch, "WakeByAddressAll");
        if (w && ws && wa) {
            g_pfn_wait_on_addr = w;
            g_pfn_wake_single = ws;
            g_pfn_wake_all = wa;
        }
    }
    return TRUE;
}

static Win7SynchBucket* bucket_for(volatile const VOID* addr) {
    ULONG_PTR v = (ULONG_PTR)addr;
    return &g_synch_buckets[((v >> 4) ^ (v >> 12)) & (WIN7_SYNCH_BUCKETS - 1)];
}

static BOOL addr_equals(volatile const VOID* a, const VOID* b, SIZE_T sz) {
    switch (sz) {
        case 1: return *(volatile const BYTE*)a == *(const BYTE*)b;
        case 2: return *(volatile const WORD*)a == *(const WORD*)b;
        case 4: return *(volatile const DWORD*)a == *(const DWORD*)b;
        case 8: return *(volatile const ULONGLONG*)a == *(const ULONGLONG*)b;
        default: return FALSE;
    }
}

static BOOL WINAPI tsedit_WaitOnAddress(
    volatile VOID* Address,
    PVOID CompareAddress,
    SIZE_T AddressSize,
    DWORD dwMilliseconds
) {
    InitOnceExecuteOnce(&g_init_synch, init_synch, NULL, NULL);
    if (g_pfn_wait_on_addr) {
        return g_pfn_wait_on_addr(Address, CompareAddress, AddressSize, dwMilliseconds);
    }
    if (!Address || !CompareAddress ||
        (AddressSize != 1 && AddressSize != 2 && AddressSize != 4 && AddressSize != 8)) {
        SetLastError(ERROR_INVALID_PARAMETER);
        return FALSE;
    }
    Win7SynchBucket* b = bucket_for(Address);
    ULONGLONG start_ms = (dwMilliseconds != INFINITE && dwMilliseconds != 0) ? GetTickCount64() : 0;
    AcquireSRWLockExclusive(&b->lock);
    while (addr_equals(Address, CompareAddress, AddressSize)) {
        DWORD rem = dwMilliseconds;
        if (dwMilliseconds != INFINITE && dwMilliseconds != 0) {
            ULONGLONG elapsed = GetTickCount64() - start_ms;
            if (elapsed >= dwMilliseconds) {
                ReleaseSRWLockExclusive(&b->lock);
                SetLastError(ERROR_TIMEOUT);
                return FALSE;
            }
            rem = (DWORD)(dwMilliseconds - elapsed);
        }
        if (!SleepConditionVariableSRW(&b->cv, &b->lock, rem, 0)) {
            DWORD err = GetLastError();
            ReleaseSRWLockExclusive(&b->lock);
            SetLastError(err);
            return FALSE;
        }
    }
    ReleaseSRWLockExclusive(&b->lock);
    return TRUE;
}

static VOID WINAPI tsedit_WakeByAddressSingle(PVOID Address) {
    InitOnceExecuteOnce(&g_init_synch, init_synch, NULL, NULL);
    if (g_pfn_wake_single) {
        g_pfn_wake_single(Address);
        return;
    }
    if (!Address) return;
    Win7SynchBucket* b = bucket_for(Address);
    AcquireSRWLockExclusive(&b->lock);
    WakeAllConditionVariable(&b->cv);
    ReleaseSRWLockExclusive(&b->lock);
}

static VOID WINAPI tsedit_WakeByAddressAll(PVOID Address) {
    InitOnceExecuteOnce(&g_init_synch, init_synch, NULL, NULL);
    if (g_pfn_wake_all) {
        g_pfn_wake_all(Address);
        return;
    }
    if (!Address) return;
    Win7SynchBucket* b = bucket_for(Address);
    AcquireSRWLockExclusive(&b->lock);
    WakeAllConditionVariable(&b->cv);
    ReleaseSRWLockExclusive(&b->lock);
}

/* --- CoTaskMemFree (forwarded directly to ole32.dll so combase.dll is not required on Win7) --- */
typedef VOID (WINAPI *PFN_COTASKMEMFREE)(LPVOID);
static PFN_COTASKMEMFREE g_pfn_cotaskmemfree = NULL;
static INIT_ONCE g_init_com = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK init_com(PINIT_ONCE once, PVOID param, PVOID* ctx) {
    (void)once; (void)param; (void)ctx;
    HMODULE ole = load_sys_dll(L"ole32.dll");
    if (ole) {
        g_pfn_cotaskmemfree = (PFN_COTASKMEMFREE)GetProcAddress(ole, "CoTaskMemFree");
    }
    return TRUE;
}

static VOID WINAPI tsedit_CoTaskMemFree(LPVOID pv) {
    InitOnceExecuteOnce(&g_init_com, init_com, NULL, NULL);
    if (g_pfn_cotaskmemfree) {
        g_pfn_cotaskmemfree(pv);
    }
}

/* IAT pointer overrides resolved before import libraries by MSVC link.exe */
#ifdef _M_IX86
/* External x86 tail-jump shims referenced by assets/win7_compat_x86.asm (__imp__* IAT slots) */
__declspec(naked) void __stdcall tsedit_x86_GetSystemTimePreciseAsFileTime(void) { __asm { jmp tsedit_GetSystemTimePreciseAsFileTime } }
__declspec(naked) void __stdcall tsedit_x86_ProcessPrng(void) { __asm { jmp tsedit_ProcessPrng } }
__declspec(naked) void __stdcall tsedit_x86_WaitOnAddress(void) { __asm { jmp tsedit_WaitOnAddress } }
__declspec(naked) void __stdcall tsedit_x86_WakeByAddressSingle(void) { __asm { jmp tsedit_WakeByAddressSingle } }
__declspec(naked) void __stdcall tsedit_x86_WakeByAddressAll(void) { __asm { jmp tsedit_WakeByAddressAll } }
__declspec(naked) void __stdcall tsedit_x86_CoTaskMemFree(void) { __asm { jmp tsedit_CoTaskMemFree } }
#else
const void* const __imp_GetSystemTimePreciseAsFileTime = (const void*)tsedit_GetSystemTimePreciseAsFileTime;
const void* const __imp_ProcessPrng = (const void*)tsedit_ProcessPrng;
const void* const __imp_WaitOnAddress = (const void*)tsedit_WaitOnAddress;
const void* const __imp_WakeByAddressSingle = (const void*)tsedit_WakeByAddressSingle;
const void* const __imp_WakeByAddressAll = (const void*)tsedit_WakeByAddressAll;
const void* const __imp_CoTaskMemFree = (const void*)tsedit_CoTaskMemFree;
#endif
