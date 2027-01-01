// IShellLink uses the user's normal, visible Startup folder. Never edit
// Explorer's approval flags. Only remove a link pointing at this executable.
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shlobj.h>

int sovia_startup_link(const wchar_t *path, const wchar_t *exe, int toggle) {
    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    if (FAILED(hr)) return -1;
    IShellLinkW *link = NULL;
    IPersistFile *file = NULL;
    int state = -1;
    if (FAILED(CoCreateInstance(&CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER,
                                &IID_IShellLinkW, (void **)&link))) goto done;
    if (FAILED(IShellLinkW_QueryInterface(link, &IID_IPersistFile, (void **)&file))) goto done;
    DWORD attrs = GetFileAttributesW(path);
    if (attrs == INVALID_FILE_ATTRIBUTES) {
        if (GetLastError() != ERROR_FILE_NOT_FOUND) goto done;
        state = 0;
        if (toggle) {
            state = -1;
            if (FAILED(IShellLinkW_SetPath(link, exe))) goto done;
            if (FAILED(IShellLinkW_SetDescription(link, L"Sovushka Cursor"))) goto done;
            if (SUCCEEDED(IPersistFile_Save(file, path, TRUE))) state = 1;
        }
    } else if (!(attrs & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT))) {
        wchar_t target[MAX_PATH] = {0};
        if (FAILED(IPersistFile_Load(file, path, STGM_READ))) goto done;
        if (IShellLinkW_GetPath(link, target, MAX_PATH, NULL, SLGP_RAWPATH) != S_OK) goto done;
        if (CompareStringOrdinal(exe, -1, target, -1, TRUE) != CSTR_EQUAL) goto done;
        state = toggle ? (DeleteFileW(path) ? 0 : -1) : 1;
    }
done:
    if (file) IPersistFile_Release(file);
    if (link) IShellLinkW_Release(link);
    CoUninitialize();
    return state;
}
