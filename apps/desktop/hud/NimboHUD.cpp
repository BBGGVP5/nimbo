// Read-only game overlay. No hooks, process handles, capture or injection.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define UNICODE
#define _UNICODE
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <shellapi.h>
#include <pdh.h>
#include <pdhmsg.h>
#include <vector>
#pragma comment(lib, "pdh.lib")
#include <iphlpapi.h>
#include <evntrace.h>
#include <evntcons.h>
#include <chrono>
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <mutex>
#include <thread>
#include <string>
#include <deque>
#pragma comment(lib, "advapi32.lib")
#pragma comment(lib, "iphlpapi.lib")
#pragma comment(lib, "user32.lib")
#pragma comment(lib, "gdi32.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "ws2_32.lib")

namespace {
using namespace std;
constexpr wchar_t windowClass[] = L"Nimbo.Gaming.HUD";
constexpr UINT callbackMsg = WM_APP + 10, toggleMsg = WM_APP + 11;
constexpr GUID dxgi = {0xca11c036,
                       0x0102,
                       0x4a2d,
                       {0xa6, 0xad, 0xf0, 0x3c, 0xfe, 0xd5, 0xd3, 0xc9}};
constexpr GUID d3d9 = {0x783aca0a,
                       0x790e,
                       0x4d7f,
                       {0x84, 0x51, 0xaa, 0x85, 0x05, 0x11, 0xc6, 0xb9}};
wstring number(double n, int decimals = 0) {
  if (!isfinite(n) || n < 0)
    return L"—";
  wchar_t s[48];
  swprintf_s(s, L"%.*f", decimals, n);
  return s;
}
struct FrameRate {
  mutex lock;
  DWORD pid = 0;
  deque<LONGLONG> times;
  void foreground(DWORD id) {
    lock_guard<mutex> guard(lock);
    if (id != pid) {
      pid = id;
      times.clear();
    }
  }
  void sample(DWORD id, LONGLONG ts) {
    lock_guard<mutex> guard(lock);
    if (!id || pid != id || (!times.empty() && ts <= times.back()))
      return;
    times.push_back(ts);
    while (times.size() > 2048 || ts - times.front() > 15000000)
      times.pop_front();
  }
  double rate(LONGLONG now) {
    lock_guard<mutex> guard(lock);
    if (times.size() < 3 || now - times.back() > 25000000 ||
        times.back() - times.front() < 2000000)
      return -1;
    return (times.size() - 1) * 10000000. / (times.back() - times.front());
  }
} frames;
void WINAPI eventCallback(EVENT_RECORD *e) {
  auto &h = e->EventHeader;
  auto id = h.EventDescriptor.Id;
  if (!((h.ProviderId == dxgi && (id == 42 || id == 55)) ||
        (h.ProviderId == d3d9 && id == 1)))
    return;
  unsigned offset = (h.Flags & EVENT_HEADER_FLAG_32_BIT_HEADER) ? 4 : 8;
  if (e->UserDataLength < offset + 4)
    return;
  unsigned flags = 0;
  memcpy(&flags, static_cast<BYTE *>(e->UserData) + offset, sizeof flags);
  if (h.ProviderId == dxgi && (flags & 1))
    return; // DXGI_PRESENT_TEST
  frames.sample(h.ProcessId, h.TimeStamp.QuadPart);
}
struct Events {
  struct Properties {
    EVENT_TRACE_PROPERTIES p{};
    wchar_t name[80]{};
  } props;
  TRACEHANDLE session = 0, consumer = INVALID_PROCESSTRACE_HANDLE;
  wstring key = L"Nimbo.HUD." + to_wstring(GetCurrentProcessId());
  thread reader;
  bool start() {
    auto &p = props.p;
    p.Wnode.BufferSize = sizeof props;
    p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    p.Wnode.ClientContext = 1;
    p.LoggerNameOffset = sizeof p;
    p.BufferSize = 32;
    p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    p.FlushTimer = 1;
    if (StartTraceW(&session, key.c_str(), &p) != ERROR_SUCCESS) {
      session = 0;
      return false;
    }
    auto enable = [&](const GUID &guid) {
      return EnableTraceEx2(session, &guid, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                            TRACE_LEVEL_INFORMATION, 0, 0, 0,
                            nullptr) == ERROR_SUCCESS;
    };
    bool modern = enable(dxgi), legacy = enable(d3d9);
    if (!modern && !legacy) {
      stop();
      return false;
    }
    EVENT_TRACE_LOGFILEW log{};
    log.LoggerName = key.data();
    log.EventRecordCallback = eventCallback;
    log.ProcessTraceMode =
        PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_REAL_TIME;
    consumer = OpenTraceW(&log);
    if (consumer == INVALID_PROCESSTRACE_HANDLE) {
      stop();
      return false;
    }
    reader = thread([this] { ProcessTrace(&consumer, 1, nullptr, nullptr); });
    return true;
  }
  void stop() {
    if (session) {
      ControlTraceW(session, nullptr, &props.p, EVENT_TRACE_CONTROL_STOP);
      session = 0;
    }
    if (consumer != INVALID_PROCESSTRACE_HANDLE)
      CloseTrace(consumer);
    if (reader.joinable())
      reader.join();
    consumer = INVALID_PROCESSTRACE_HANDLE;
  }
  ~Events() { stop(); }
} trace;

atomic<bool> closing{false}, probe{false};
atomic<int> delay{-1};
int measure() {
  auto sock = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
  if (sock == INVALID_SOCKET)
    return -1;
  u_long on = 1;
  int result = -1;
  if (ioctlsocket(sock, FIONBIO, &on) == 0) {
    sockaddr_in target{};
    target.sin_family = AF_INET;
    target.sin_port = htons(443);
    InetPtonW(AF_INET, L"1.1.1.1", &target.sin_addr);
    fd_set writes, errors;
    FD_ZERO(&writes);
    FD_SET(sock, &writes);
    errors = writes;
    timeval wait{1, 0};
    auto begin = chrono::steady_clock::now();
    if (connect(sock, reinterpret_cast<sockaddr *>(&target), sizeof target) ==
            0 ||
        (WSAGetLastError() == WSAEWOULDBLOCK &&
         select(0, nullptr, &writes, &errors, &wait) > 0 &&
         FD_ISSET(sock, &writes) && !FD_ISSET(sock, &errors))) {
      result = max(1, int(chrono::duration_cast<chrono::milliseconds>(
                              chrono::steady_clock::now() - begin)
                              .count()));
    }
  }
  closesocket(sock);
  return result;
}
void worker() {
  WSADATA wsa{};
  if (WSAStartup(MAKEWORD(2, 2), &wsa))
    return;
  while (!closing) {
    if (probe)
      delay = measure();
    else
      delay = -1;
    for (int n = 0; n < 20 && !closing && probe; ++n)
      Sleep(100);
    if (!probe)
      Sleep(100);
  }
  WSACleanup();
}

ULONGLONG ticks(FILETIME f) {
  ULARGE_INTEGER a{};
  a.LowPart = f.dwLowDateTime;
  a.HighPart = f.dwHighDateTime;
  return a.QuadPart;
}
// Highest engine utilization attributed to the foreground process. Optional on
// older drivers. No process handle, injection or elevated privileges required.
struct GpuMeter {
  PDH_HQUERY query = nullptr;
  PDH_HCOUNTER counter = nullptr;
  ~GpuMeter() { stop(); }
  void stop() {
    if (query) PdhCloseQuery(query);
    query = nullptr;
    counter = nullptr;
  }
  double read(DWORD pid) {
    if (!query) {
      if (PdhOpenQueryW(nullptr, 0, &query) != ERROR_SUCCESS) return -1;
      if (PdhAddEnglishCounterW(query, L"\\GPU Engine(*)\\Utilization Percentage", 0, &counter) != ERROR_SUCCESS)
        counter = nullptr;
    }
    if (!pid || !counter || PdhCollectQueryData(query) != ERROR_SUCCESS) return -1;
    DWORD size = 0, count = 0;
    if (PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &size, &count, nullptr) != PDH_MORE_DATA ||
        !size || size > 8388608) return -1;
    std::vector<unsigned char> data(size);
    auto rows = reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(data.data());
    if (PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &size, &count, rows) != ERROR_SUCCESS) return -1;
    const auto prefix = L"pid_" + std::to_wstring(pid) + L"_";
    double peak = -1;
    for (DWORD i = 0; i < count; ++i) {
      const auto &v = rows[i].FmtValue;
      if (rows[i].szName && wcsncmp(rows[i].szName, prefix.c_str(), prefix.size()) == 0 &&
          (v.CStatus == PDH_CSTATUS_VALID_DATA || v.CStatus == PDH_CSTATUS_NEW_DATA))
        peak = std::max(peak, v.doubleValue);
    }
    return std::min(100., peak);
  }
} gpuMeter;

unsigned mask = 15, corner = 0;
double down = -1, up = -1, cpu = -1, ram = -1, fps = -1, gpu = -1;
void sample() {
  DWORD id = 0;
  GetWindowThreadProcessId(GetForegroundWindow(), &id);
  frames.foreground(id);
  if (mask & 16) gpu = gpuMeter.read(id);
  FILETIME time{}, i{}, k{}, u{};
  GetSystemTimeAsFileTime(&time);
  fps = frames.rate(ticks(time));
  static ULONGLONG last = 0, idle = 0, incoming = 0, outgoing = 0, when = 0;
  if (GetSystemTimes(&i, &k, &u)) {
    auto total = ticks(k) + ticks(u);
    if (last && total > last)
      cpu = clamp(100. - 100. * (ticks(i) - idle) / (total - last), 0., 100.);
    last = total;
    idle = ticks(i);
  }
  MEMORYSTATUSEX m{};
  m.dwLength = sizeof m;
  if (GlobalMemoryStatusEx(&m))
    ram = m.dwMemoryLoad;
  MIB_IF_TABLE2 *table = nullptr;
  up = down = -1;
  if (GetIfTable2Ex(MibIfTableNormal, &table) == NO_ERROR) {
    ULONGLONG rx = 0, tx = 0, now = GetTickCount64();
    for (ULONG n = 0; n < table->NumEntries; ++n) {
      auto &a = table->Table[n];
      if (a.OperStatus != IfOperStatusUp ||
          !a.InterfaceAndOperStatusFlags.HardwareInterface)
        continue;
      rx += a.InOctets;
      tx += a.OutOctets;
    }
    FreeMibTable(table);
    if (when && now > when && rx >= incoming && tx >= outgoing) {
      double scale = .008 / (now - when);
      down = (rx - incoming) * scale;
      up = (tx - outgoing) * scale;
    }
    when = now;
    incoming = rx;
    outgoing = tx;
  }
}

bool show = true, etw = false;
HWND window = nullptr;
NOTIFYICONDATAW tray{};
int scale(int x) { return MulDiv(x, int(GetDpiForWindow(window)), 96); }
void layout() {
  RECT a{};
  MONITORINFO info{sizeof info};
  if (GetMonitorInfoW(
          MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY),
          &info))
    a = info.rcWork;
  else
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &a, 0);
  int rows = 0;
  for (int bit = 1; bit < 32; bit *= 2)
    if (mask & bit)
      ++rows;
  int w = scale(244), h = scale(44 + rows * 27);
  int x = corner & 1 ? a.right - w - scale(18) : a.left + scale(18),
      y = corner & 2 ? a.bottom - h - scale(18) : a.top + scale(18);
  auto region = CreateRoundRectRgn(0, 0, w + 1, h + 1, scale(28), scale(28));
  if (!SetWindowRgn(window, region, FALSE))
    DeleteObject(region);
  SetWindowPos(window, HWND_TOPMOST, x, y, w, h,
               SWP_NOACTIVATE | (show ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
  probe = show && (mask & 2);
}
void render(HDC dc) {
  RECT r{};
  GetClientRect(window, &r);
  auto mem = CreateCompatibleDC(dc);
  auto image = CreateCompatibleBitmap(dc, r.right, r.bottom);
  auto previous = SelectObject(mem, image);
  HBRUSH bg = CreateSolidBrush(RGB(16, 18, 21));
  FillRect(mem, &r, bg);
  DeleteObject(bg);
  SetBkMode(mem, TRANSPARENT);
  auto font = [](int size, int weight) {
    return CreateFontW(-scale(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET,
                       0, 0, ANTIALIASED_QUALITY, 0, L"Segoe UI");
  };
  HFONT label = font(13, 500), value = font(15, 700);
  auto oldFont = SelectObject(mem, label);
  auto text = [&](wstring s, int y, HFONT face, COLORREF color,
                  bool right = false) {
    RECT box{scale(16), scale(y), r.right - scale(16), scale(y + 24)};
    SelectObject(mem, face);
    SetTextColor(mem, color);
    DrawTextW(mem, s.c_str(), -1, &box,
              DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX |
                  (right ? DT_RIGHT : DT_LEFT));
  };
  constexpr auto mint = RGB(149, 235, 192), grey = RGB(180, 187, 195),
                 white = RGB(248, 248, 248);
  text(L"nimbo", 6, value, white);
  text(L"GAMING", 6, label, mint, true);
  RECT rule{scale(16), scale(33), r.right - scale(16), scale(34)};
  auto border = CreateSolidBrush(RGB(54, 58, 65));
  FillRect(mem, &rule, border);
  DeleteObject(border);
  int y = 38;
  auto row = [&](wstring title, wstring result, COLORREF color) {
    text(title, y, label, grey);
    text(result, y, value, color, true);
    y += 27;
  };
  if (mask & 1)
    row(L"FPS  /  DirectX", etw ? number(fps) : L"—", mint);
  if (mask & 2)
    row(L"TCP  /  1.1.1.1", delay > 0 ? number(delay) + L" мс" : L"—", white);
  if (mask & 4)
    row(L"↓ ↑  Мбит/с", number(down, 1) + L"   /   " + number(up, 1), white);
  if (mask & 8)
    row(L"CPU  /  RAM", number(cpu) + L"%   /   " + number(ram) + L"%", white);
  if (mask & 16)
    row(L"GPU  /  окно", gpu >= 0 ? number(gpu) + L"%" : L"—", white);
  BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
  SelectObject(mem, oldFont);
  DeleteObject(label);
  DeleteObject(value);
  SelectObject(mem, previous);
  DeleteObject(image);
  DeleteDC(mem);
}
void toggle() {
  show = !show;
  layout();
}
void menu() {
  auto m = CreatePopupMenu();
  auto item = [&](int cmd, const wchar_t *name, bool check = false) {
    AppendMenuW(m, MF_STRING | (check ? MF_CHECKED : 0), cmd, name);
  };
  item(1, L"Показывать   Ctrl+Alt+F8", show);
  AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
  item(2, etw ? L"FPS активного окна DirectX" : L"FPS    —    ETW недоступен",
       mask & 1);
  item(3, L"Пинг TCP до 1.1.1.1", mask & 2);
  item(4, L"Сеть  ·  приём и отдача", mask & 4);
  item(5, L"Процессор и память", mask & 8);
  item(6, L"GPU активного окна · пиковый движок", mask & 16);
  AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
  item(10, L"Слева вверху", corner == 0);
  item(11, L"Справа вверху", corner == 1);
  item(12, L"Слева внизу", corner == 2);
  item(13, L"Справа внизу", corner == 3);
  AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
  item(20, L"Закрыть оверлей");
  POINT cur;
  GetCursorPos(&cur);
  SetForegroundWindow(window);
  int cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, cur.x, cur.y, 0,
                           window, nullptr);
  DestroyMenu(m);
  PostMessageW(window, WM_NULL, 0, 0);
  if (cmd == 20) {
    DestroyWindow(window);
    return;
  }
  if (cmd == 1)
    show = !show;
  if (cmd >= 2 && cmd <= 6) {
    unsigned change = 1u << (cmd - 2);
    if (mask != change)
      mask ^= change;
  }
  if (cmd >= 10 && cmd <= 13)
    corner = cmd - 10;
  if (!(mask & 16)) { gpuMeter.stop(); gpu = -1; }
  if ((mask & 1) && !etw)
    etw = trace.start();
  if (!(mask & 1) && etw) {
    trace.stop();
    etw = false;
  }
  layout();
  InvalidateRect(window, nullptr, FALSE);
}
LRESULT CALLBACK Wnd(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
  static auto restore = RegisterWindowMessageW(L"TaskbarCreated");
  if (msg == restore && tray.hWnd) {
    Shell_NotifyIconW(NIM_ADD, &tray);
    return 0;
  }
  switch (msg) {
  case WM_TIMER:
    if (show) {
      sample();
      InvalidateRect(w, nullptr, FALSE);
    }
    return 0;
  case WM_PAINT: {
    PAINTSTRUCT ps{};
    auto dc = BeginPaint(w, &ps);
    if (window)
      render(dc);
    EndPaint(w, &ps);
    return 0;
  }
  case WM_ERASEBKGND:
    return 1;
  case WM_NCHITTEST:
    return HTTRANSPARENT;
  case WM_DISPLAYCHANGE:
  case WM_DPICHANGED:
    if (window)
      layout();
    return 0;
  case toggleMsg:
  case WM_HOTKEY:
    toggle();
    return 0;
  case callbackMsg:
    if (lp == WM_RBUTTONUP)
      menu();
    else if (lp == WM_LBUTTONUP)
      toggle();
    return 0;
  case WM_DESTROY:
    closing = true;
    UnregisterHotKey(w, 1);
    Shell_NotifyIconW(NIM_DELETE, &tray);
    PostQuitMessage(0);
    return 0;
  }
  return DefWindowProcW(w, msg, wp, lp);
}
int run(bool test) {
  HANDLE unique = CreateMutexW(nullptr, FALSE, L"Local\\Nimbo.Gaming.HUD");
  if (!unique)
    return 1;
  if (GetLastError() == ERROR_ALREADY_EXISTS) {
    if (!test)
      PostMessageW(FindWindowW(windowClass, nullptr), toggleMsg, 0, 0);
    CloseHandle(unique);
    return test ? 2 : 0;
  }
  SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
  auto instance = GetModuleHandleW(nullptr);
  WNDCLASSW c{};
  c.lpfnWndProc = Wnd;
  c.lpszClassName = windowClass;
  c.hInstance = instance;
  if (!RegisterClassW(&c))
    return 3;
  window =
      CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE |
                          WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                      windowClass, L"Nimbo Gaming", WS_POPUP, 0, 0, 0, 0,
                      nullptr, nullptr, instance, nullptr);
  if (!window)
    return 4;
  SetLayeredWindowAttributes(window, 0, 236, LWA_ALPHA);
  if (test) {
    show = false;
    layout();
    frames.foreground(7);
    for (unsigned i = 0; i < 60; ++i)
      frames.sample(7, i * 166667);
    if (abs(frames.rate(10000000) - 60.) > .01 || frames.rate(50000000) >= 0)
      return 5;
    frames.foreground(8);
    if (frames.rate(10000000) >= 0)
      return 6;
    sample();
    Sleep(120);
    sample();
    auto dc = GetDC(window);
    render(dc);
    ReleaseDC(window, dc);
    auto status = trace.start();
    trace.stop();
    DestroyWindow(window);
    CloseHandle(unique);
    return status ? 0 : 7;
  }
  tray.cbSize = sizeof tray;
  tray.hWnd = window;
  tray.uID = 1;
  tray.uCallbackMessage = callbackMsg;
  tray.uFlags = NIF_TIP | NIF_ICON | NIF_MESSAGE;
  tray.hIcon = LoadIconW(instance, MAKEINTRESOURCEW(1));
  if (!tray.hIcon)
    tray.hIcon = LoadIconW(nullptr, IDI_APPLICATION);
  wcscpy_s(tray.szTip, L"Nimbo Gaming   ·   Ctrl+Alt+F8");
  if (!Shell_NotifyIconW(NIM_ADD, &tray))
    return 8;
  RegisterHotKey(window, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F8);
  etw = trace.start();
  sample();
  layout();
  SetTimer(window, 1, 500, nullptr);
  thread network(worker);
  MSG msg;
  while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
    TranslateMessage(&msg);
    DispatchMessageW(&msg);
  }
  closing = true;
  trace.stop();
  network.join();
  CloseHandle(unique);
  return 0;
}
} // namespace
extern "C" int nimbo_hud(int test) noexcept {
  try {
    return run(test != 0);
  } catch (...) {
    return 9;
  }
}
#ifdef NIMBO_HUD_STANDALONE
int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR cmd, int) {
  return nimbo_hud(wcscmp(cmd, L"--selftest") == 0);
}
#endif
