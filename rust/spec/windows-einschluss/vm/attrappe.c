/* attrappe.c: the stand-in library of the attrappe block (contract windows-einschluss, addendum "DLL-Suche im Dienstweg", point 7;
 * LIESMICH.md in this folder). It lies in the folder of a program under the name of a library. When loaded, DllMain writes a mark
 * <folder>\<dllname>__<exename>__<pid>.txt with both full paths into C:\ProgramData\wb-dll-marke or C:\Windows\Temp\wb-dll-marke
 * (the first writable one) and stays loaded (TRUE), so the module list of the process shows it too. It has no exports.
 * Build: x86_64-w64-mingw32-gcc -O2 -Wall -Werror -shared -municode attrappe.c -o attrappe.dll
 */
#include <windows.h>
#include <wchar.h>

static const wchar_t *basis(const wchar_t *p) {
    const wchar_t *b = p;
    for (const wchar_t *q = p; *q; q++)
        if (*q == L'\\' || *q == L'/') b = q + 1;
    return b;
}

static int schreiben(const wchar_t *ordner, const wchar_t *dll, const wchar_t *exe) {
    wchar_t datei[1200];
    swprintf(datei, 1200, L"%ls\\%ls__%ls__%lu.txt", ordner, basis(dll), basis(exe), (unsigned long)GetCurrentProcessId());
    HANDLE h = CreateFileW(datei, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return 0;
    char text[2400];
    int n = WideCharToMultiByte(CP_UTF8, 0, dll, -1, text, 1100, NULL, NULL);
    if (n > 0) text[n - 1] = '\n';
    int m = WideCharToMultiByte(CP_UTF8, 0, exe, -1, text + (n > 0 ? n : 0), 1100, NULL, NULL);
    DWORD l = (DWORD)((n > 0 ? n : 0) + (m > 0 ? m - 1 : 0)), g = 0;
    WriteFile(h, text, l, &g, NULL);
    CloseHandle(h);
    return 1;
}

BOOL WINAPI DllMain(HINSTANCE inst, DWORD grund, LPVOID frei) {
    (void)frei;
    if (grund != DLL_PROCESS_ATTACH) return TRUE;
    wchar_t dll[MAX_PATH] = L"?", exe[MAX_PATH] = L"?";
    GetModuleFileNameW(inst, dll, MAX_PATH);
    GetModuleFileNameW(NULL, exe, MAX_PATH);
    if (!schreiben(L"C:\\ProgramData\\wb-dll-marke", dll, exe)) schreiben(L"C:\\Windows\\Temp\\wb-dll-marke", dll, exe);
    return TRUE;
}
