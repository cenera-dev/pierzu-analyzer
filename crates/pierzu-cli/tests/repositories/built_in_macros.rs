//! The calling conventions of the Windows and Vulkan headers: read like names in `[cpp] ignored_macros` in every project.

use crate::support::{TempRepo, found_and_findings, pierzu, stdout};

const WINDOWS_CODE: &str = "\
#include <windows.h>
#include <cstddef>
#include <cstdlib>
#define VKAPI_ATTR
#define VKAPI_CALL __stdcall
#define VKAPI_PTR VKAPI_CALL
typedef int VkBool32;
typedef void (CALLBACK *timer_callback)(int);
typedef VkBool32 (VKAPI_PTR *debug_function)(int severity, void* user);
void register_callback(void (CALLBACK *callback)(int));
template <std::size_t INDEX>
VOID NTAPI pass_on(PVOID value) {
    if (value == nullptr) {
        abort();
    }
}
DWORD WINAPI run_thread(LPVOID parameter) { return parameter != nullptr; }
int PASCAL old_style(int x) { return x + 1; }
LRESULT CALLBACK window_procedure(HWND window, UINT message, WPARAM w, LPARAM l);
VKAPI_ATTR VkBool32 VKAPI_CALL debug_callback(int severity, void* user) {
    return severity > 1 && user != nullptr;
}
struct Holder {
    static VOID NTAPI on_fiber(PVOID value);
    HRESULT STDMETHODCALLTYPE query(int id);
    int __stdcall plain(int x);
    int __cdecl counted(int x);
    int __fastcall fast(int x);
    int __vectorcall vector(int x);
};
int APIENTRY wWinMain(HINSTANCE instance, HINSTANCE previous, LPWSTR command, int show) {
    return show + (instance == previous) + (command == nullptr);
}
";

/// The project defines the names itself, one of them as nothing.
const PROJECT_DEFINITIONS: &str = "\
#include <cstdlib>
#define NTAPI __stdcall
#define CALLBACK __stdcall
#define WINAPI
typedef void (CALLBACK *timer_callback)(int);
template <int INDEX>
void NTAPI pass_on(void* value) {
    if (value == nullptr) {
        abort();
    }
}
int WINAPI first(int x) { return x + 1; }
";

fn repo_with(name: &str, source: &str) -> TempRepo {
    let repo = TempRepo::new(&format!("built-in-macros-{name}"));
    repo.write("src/a.cpp", source);
    repo
}

/// No export macro is found, and `line metric` of each finding.
#[track_caller]
fn assert_findings(repo: &TempRepo, expected: &[&str]) {
    let (found, findings) = found_and_findings(repo, ".");
    assert!(found.is_empty(), "a built-in name is not found: {found:?}");
    assert_eq!(findings, expected);
}

#[test]
fn windows_and_vulkan_calling_conventions_are_read_without_configuration() {
    let repo = repo_with("windows", WINDOWS_CODE);
    assert_findings(&repo, &["14 panicking_shortcuts"]);
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(
        text.contains("\nmeasured  100% of the code lines\n"),
        "{text}"
    );
}

#[test]
fn a_definition_in_the_project_does_not_change_the_reading() {
    let repo = repo_with("defined", PROJECT_DEFINITIONS);
    assert_findings(&repo, &["9 panicking_shortcuts"]);
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(!text.contains("export macros"), "{text}");
    repo.write(
        "pierzu.toml",
        "[cpp]\nignored_macros = [\"NTAPI\", \"WINAPI\"]\n",
    );
    assert_findings(&repo, &["9 panicking_shortcuts"]);
}
