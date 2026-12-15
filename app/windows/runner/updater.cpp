#include "updater.h"

#include <flutter/standard_method_codec.h>
#include <winsparkle.h>

#define AIR_WIDEN2(x) L##x
#define AIR_WIDEN(x) AIR_WIDEN2(x)
#define AIR_STRINGIFY2(x) #x
#define AIR_STRINGIFY(x) AIR_STRINGIFY2(x)

namespace
{

  HWND g_main_window = nullptr;
  bool g_started = false;

  int __cdecl CanShutdown() { return 1; }

  void __cdecl RequestShutdown() { PostMessage(g_main_window, WM_CLOSE, 0, 0); }

} // namespace

void StartUpdater(HWND main_window)
{
  g_main_window = main_window;

  // Without a valid key WinSparkle would accept unsigned updates, so we
  // rather run without updates.
  if (!win_sparkle_set_eddsa_public_key(AIR_WINSPARKLE_PUBLIC_KEY))
  {
    OutputDebugString(L"Invalid EdDSA public key, the updater stays off\n");
    return;
  }
  win_sparkle_set_appcast_url(AIR_APPCAST_URL);
  win_sparkle_set_app_details(
      L"Phoenix R&D GmbH", L"Air",
      AIR_WIDEN(AIR_STRINGIFY(FLUTTER_VERSION_MAJOR) "." AIR_STRINGIFY(
          FLUTTER_VERSION_MINOR) "." AIR_STRINGIFY(FLUTTER_VERSION_PATCH)));
  // The appcast compares build numbers. ProductVersion is
  // `<version>+<build>`, which WinSparkle would rank below `<version>`.
  win_sparkle_set_app_build_version(
      AIR_WIDEN(AIR_STRINGIFY(FLUTTER_VERSION_BUILD)));
  win_sparkle_set_can_shutdown_callback(CanShutdown);
  win_sparkle_set_shutdown_request_callback(RequestShutdown);
  win_sparkle_init();
  g_started = true;
}

void StopUpdater()
{
  if (g_started)
  {
    win_sparkle_cleanup();
    g_started = false;
  }
}

std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>>
CreateUpdaterChannel(flutter::BinaryMessenger *messenger)
{
  auto channel = std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
      messenger, "ms.air/updater",
      &flutter::StandardMethodCodec::GetInstance());
  channel->SetMethodCallHandler([](const auto &call, auto result)
                                {
    if (call.method_name() == "isAvailable") {
      result->Success(flutter::EncodableValue(g_started));
    } else if (call.method_name() == "checkForUpdates") {
      if (g_started) {
        win_sparkle_check_update_with_ui();
      }
      result->Success();
    } else {
      result->NotImplemented();
    } });
  return channel;
}
