#ifndef RUNNER_UPDATER_H_
#define RUNNER_UPDATER_H_

#include <flutter/binary_messenger.h>
#include <flutter/encodable_value.h>
#include <flutter/method_channel.h>
#include <windows.h>

#include <memory>

// WinSparkle, the updater of the direct download. Only built when CI sets an
// appcast URL (AIR_DIRECT_DISTRIBUTION), see the top-level CMakeLists.txt.

// Starts the background update checks. An update closes |main_window| before
// it runs the installer.
void StartUpdater(HWND main_window);

void StopUpdater();

// Answers the `ms.air/updater` method channel of the Dart side.
std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>>
CreateUpdaterChannel(flutter::BinaryMessenger* messenger);

#endif  // RUNNER_UPDATER_H_
