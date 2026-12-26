/* What Microsoft's loader for the web view (WebView2LoaderStatic.lib) expects from Microsoft's own compiler, for MinGW.
 *
 * With it the loader is part of ATLAS.exe, as it is in a program made with Microsoft's compiler. Without it every ATLAS.exe
 * would need a WebView2Loader.dll beside it, and an update could not be one file. tools/nas-build-windows.sh puts it in.
 *
 * The loader is C++ without exceptions, so this is all of it: memory, objects that are made once, and two safety checks. */
#include <stdint.h>
#include <stdlib.h>
#include <windows.h>

/* new and delete, under the names Microsoft's compiler gives them. */
#define NAMED(theirs, ours) asm(".text\n.globl \"" theirs "\"\n\"" theirs "\": jmp " ours "\n")
void *atlas_new(size_t size, const void *tag) { (void)tag; return malloc(size ? size : 1); }
/* This one has no way to say that there is no memory left. */
void *atlas_new_array(size_t size) {
    void *it = malloc(size ? size : 1);
    if (!it) abort();
    return it;
}
void atlas_delete(void *it) { free(it); }
NAMED("??2@YAPEAX_KAEBUnothrow_t@std@@@Z", "atlas_new");
NAMED("??_U@YAPEAX_K@Z", "atlas_new_array");
NAMED("??3@YAXPEAX_K@Z", "atlas_delete");
NAMED("??_V@YAXPEAX@Z", "atlas_delete");
/* What is said to `new` so that it answers without a word when there is no memory. Nobody reads it. */
asm(".section .rdata,\"dr\"\n"
    ".globl \"?nothrow@std@@3Unothrow_t@1@B\"\n"
    "\"?nothrow@std@@3Unothrow_t@1@B\": .long 0\n"
    ".text\n");

/* Objects that are made at their first use. The mark of one is 0 at first, -1 while it is made, and 1 when it is there. The
 * loader compares it with a number of the thread's own, to pass by here quickly later on. That number is the lowest there is
 * and stays so: then it asks here each time, which is right too. It has to lie behind MinGW's own start of what each thread
 * has (.tls), or the loader reads a 0 there, takes nothing for made, and finds no web view. */
static SRWLOCK once = SRWLOCK_INIT;
static CONDITION_VARIABLE made = CONDITION_VARIABLE_INIT;
void _Init_thread_header(int *mark) {
    AcquireSRWLockExclusive(&once);
    while (*mark == -1) SleepConditionVariableSRW(&made, &once, INFINITE, 0);
    if (*mark == 0) *mark = -1;
    ReleaseSRWLockExclusive(&once);
}
void _Init_thread_footer(int *mark) {
    AcquireSRWLockExclusive(&once);
    *mark = 1;
    ReleaseSRWLockExclusive(&once);
    WakeAllConditionVariable(&made);
}
asm(".section .tls$M,\"dw\"\n"
    ".balign 4\n"
    ".globl _Init_thread_epoch\n"
    "_Init_thread_epoch: .long 0x80000000\n"
    ".text\n");

/* A call through a pointer goes by here, with the pointer in rax. In a program that Windows guards it would be checked. */
asm(".text\n"
    ".globl atlas_dispatch\n"
    "atlas_dispatch: jmp *%rax\n");
extern void atlas_dispatch(void);
void (*const __guard_dispatch_icall_fptr)(void) = atlas_dispatch;

/* A word on the stack behind each buffer, which must be the same when the function ends. */
uintptr_t __security_cookie = 0x2B992DDFA232;
__attribute__((constructor)) static void another_word_each_time(void) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    /* Without the two highest bytes, as Microsoft's: so no text that runs over can hold it. */
    __security_cookie = (__security_cookie ^ (uintptr_t)now.QuadPart ^ (uintptr_t)&now ^ ((uintptr_t)GetCurrentProcessId() << 24)) & 0xFFFFFFFFFFFF;
}
void __security_check_cookie(uintptr_t found) {
    if (found != __security_cookie) __fastfail(FAST_FAIL_STACK_COOKIE_CHECK_FAILURE);
}
