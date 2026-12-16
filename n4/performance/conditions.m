// macOS playback preflight. Record display and output properties without device
// names, unrelated window metadata, account information or input events.
#import <CoreAudio/CoreAudio.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>

static OSStatus property(AudioObjectID object, AudioObjectPropertySelector key,
                         UInt32 size, void *value) {
    AudioObjectPropertyAddress address = {key, kAudioObjectPropertyScopeGlobal,
                                          kAudioObjectPropertyElementMain};
    return AudioObjectGetPropertyData(object, &address, 0, NULL, &size, value);
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        CGDirectDisplayID display = CGMainDisplayID();
        CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display);
        NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        AudioDeviceID output = kAudioObjectUnknown;
        Float64 rate = 0;
        if (!mode || !session ||
            property(kAudioObjectSystemObject, kAudioHardwarePropertyDefaultOutputDevice,
                     sizeof(output), &output) ||
            property(output, kAudioDevicePropertyNominalSampleRate, sizeof(rate), &rate)) {
            return 1;
        }
        NSProcessInfo *process = [NSProcessInfo processInfo];
        NSMutableDictionary *data = [@{
            @"display": @(display),
            @"width": @(CGDisplayPixelsWide(display)),
            @"height": @(CGDisplayPixelsHigh(display)),
            @"refresh": @(CGDisplayModeGetRefreshRate(mode)),
            @"active": @(CGDisplayIsActive(display) && !CGDisplayIsAsleep(display)),
            @"console": @([session[@"kCGSSessionOnConsoleKey"] boolValue]),
            @"locked": @([session[@"CGSSessionScreenIsLocked"] boolValue]),
            @"low_power": @(process.lowPowerModeEnabled),
            @"thermal": @(process.thermalState),
            @"output": @(output),
            @"physical_hz": @(rate)
        } mutableCopy];
        CGDisplayModeRelease(mode);
        if (argc == 2) {
            pid_t pid = atoi(argv[1]);
            NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
                kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
                kCGNullWindowID));
            for (NSDictionary *window in windows) {
                if ([window[(__bridge NSString *)kCGWindowOwnerPID] intValue] == pid &&
                    [window[(__bridge NSString *)kCGWindowLayer] intValue] == 0) {
                    NSDictionary *bounds = window[(__bridge NSString *)kCGWindowBounds];
                    data[@"window"] = @[bounds[@"Width"], bounds[@"Height"]];
                    break;
                }
            }
        }
        NSData *json = [NSJSONSerialization dataWithJSONObject:data options:0 error:nil];
        return fwrite(json.bytes, 1, json.length, stdout) == json.length ? 0 : 1;
    }
}
