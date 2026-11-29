// swallowed_errors positive (C++): `(void)call(...)` discards a call's result.
// Expected: 1 Info on line 13 in `io::File::close` (out-of-class definition).
namespace io {
int sys_close(int fd);

class File {
public:
    void close();
    int fd_ = -1;
};

void File::close() {
    (void)sys_close(fd_);
    fd_ = -1;
}
}  // namespace io
