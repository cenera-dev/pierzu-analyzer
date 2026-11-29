// panicking_shortcuts edge (C++, no counting rule for it): a member call `app.exit(0)` / `job->abort()` and a call
// qualified by another namespace (`ui::exit()`) are not the listed free functions.
// Conservative choice (fewer findings): not reported.
// Expected: no findings.
namespace ui { void exit(); }

struct App { void exit(int code); };
struct Job { void abort(); };

void close_window(App& app, Job* job) {
    app.exit(0);
    job->abort();
    ui::exit();
}
