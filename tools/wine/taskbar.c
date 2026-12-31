/* Presses a key under ATLAS's picture in the taskbar, which Wine does not have: taskbar.exe ATLAS 1. Windows tells the window of such a
 * press with WM_COMMAND, the word for it (THBN_CLICKED) and the number of the key. Says 1 when there is no such window. */
#include <stdlib.h>
#include <windows.h>

int main(int count, char **words) {
    HWND window = FindWindowA(NULL, words[1]);
    if (count != 3 || !window) return 1;
    PostMessageA(window, WM_COMMAND, MAKEWPARAM(atoi(words[2]), 0x1800), 0);
    return 0;
}
