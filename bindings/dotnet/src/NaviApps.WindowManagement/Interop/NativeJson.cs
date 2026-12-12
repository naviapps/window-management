using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;
namespace NaviApps.WindowManagement;

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct WindowJsonView { internal uint Code; internal byte* Data; internal nuint Length; }
[StructLayout(LayoutKind.Sequential)]
internal struct NativeDecodedValue { internal NativePlacementRequest PlacementRequest; internal NativeMoveRequest MovementRequest; }
internal sealed class JsonHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    public JsonHandle() : base(true) { }
    internal JsonHandle(nint owner) : this() { SetHandle(owner); }
    protected override bool ReleaseHandle() { Native.DestroyJson(handle); return true; }
}
internal static unsafe partial class Native
{
    internal static NativeDecodedValue DecodeValue(uint kind, ReadOnlySpan<byte> bytes)
    {
        EnsureAbi();
        fixed (byte* data = bytes)
        {
            var diagnostic = Project(kind, data, (nuint)bytes.Length, out var value);
            if (diagnostic != 0) _ = DecodeJson(new JsonHandle(diagnostic));
            return value;
        }
    }
    internal static string ToJson(NativePlacement value) { EnsureAbi(); return DecodeJson(EncodePlacement(value)); }
    internal static string ToJson(NativeDisplayTarget value) { EnsureAbi(); return DecodeJson(EncodeDisplayTarget(value)); }
    internal static string ToJson(NativePlacementRequest value) { EnsureAbi(); return DecodeJson(EncodePlacementRequest(value)); }
    internal static string ToJson(NativeMoveRequest value) { EnsureAbi(); return DecodeJson(EncodeMoveRequest(value)); }
    private static string DecodeJson(JsonHandle owner)
    {
        using (owner)
        {
            if (owner.IsInvalid) throw new InvalidOperationException("Native JSON owner is unavailable.");
            var view = JsonView(owner);
            if (view.Data == null) throw new InvalidOperationException("Native JSON bytes are unavailable.");
            var text = Encoding.UTF8.GetString(new ReadOnlySpan<byte>(view.Data, checked((int)view.Length)));
            if (view.Code != 0) throw new WindowDataException(text);
            return text;
        }
    }
    [DllImport(Library, EntryPoint = "window_management_value_project")] private static extern nint Project(uint kind, byte* data, nuint length, out NativeDecodedValue value);
    [DllImport(Library, EntryPoint = "window_management_placement_json")] private static extern JsonHandle EncodePlacement(NativePlacement value);
    [DllImport(Library, EntryPoint = "window_management_display_target_json")] private static extern JsonHandle EncodeDisplayTarget(NativeDisplayTarget value);
    [DllImport(Library, EntryPoint = "window_management_placement_request_json")] private static extern JsonHandle EncodePlacementRequest(NativePlacementRequest value);
    [DllImport(Library, EntryPoint = "window_management_move_request_json")] private static extern JsonHandle EncodeMoveRequest(NativeMoveRequest value);
    [DllImport(Library, EntryPoint = "window_management_json_view")] private static extern WindowJsonView JsonView(JsonHandle owner);
    [DllImport(Library, EntryPoint = "window_management_json_destroy")] internal static extern void DestroyJson(nint owner);
    [DllImport(Library, EntryPoint = "window_management_windows_request_value")] internal static extern QueryHandle Request(WindowIdentity identity, uint kind, NativeDecodedValue value, uint fallback);
}
