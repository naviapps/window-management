using System.Text;
namespace NaviApps.WindowManagement;

/// <summary>Malformed window request data rejected by the shared Rust codec.</summary>
public sealed class WindowDataException : FormatException
{
    internal WindowDataException(string message) : base(message) { }
}
internal static class WindowJson
{
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    internal static byte[] EncodeUtf8(string value)
    {
        try { return StrictUtf8.GetBytes(value); }
        catch (EncoderFallbackException) { throw new WindowDataException("Window data contains invalid Unicode."); }
    }

    internal static void ValidateUnicode(string value)
    {
        try { _ = StrictUtf8.GetByteCount(value); }
        catch (EncoderFallbackException) { throw new WindowDataException("Window data contains invalid Unicode."); }
    }
}

/// <summary>Reusable placement normalized in Rust. The factories do not query or control windows.</summary>
public sealed class WindowPlacement
{
    internal NativePlacement Value { get; }
    private WindowPlacement(NativePlacement value) => Value = value;
    private static WindowPlacement Normalize(NativePlacement value)
    {
        Native.EnsureAbi(); var result = Native.NormalizePlacement(value);
        if (result.Code != 0) throw new WindowDataException("Invalid placement kind.");
        return new(result.Value);
    }
    /// <summary>Fill the selected area.</summary>
    public static WindowPlacement Fill { get; } = Normalize(default);
    /// <summary>A clamped grid rectangle. Row zero begins at minimum Y.</summary>
    public static WindowPlacement Grid(long columns, long rows, long column, long row, long columnSpan = 1, long rowSpan = 1) =>
        Normalize(new() { Kind = 1, Columns = columns, Rows = rows, Column = column, Row = row, ColumnSpan = columnSpan, RowSpan = rowSpan });
    /// <summary>Center using ratios normalized into zero through one, including non-finite inputs.</summary>
    public static WindowPlacement Centered(double widthRatio, double heightRatio) =>
        Normalize(new() { Kind = 2, WidthRatio = widthRatio, HeightRatio = heightRatio });
    /// <summary>Canonical tagged placement JSON.</summary>
    public string ToJson() => Native.ToJson(Value);
    /// <summary>Strictly parse and normalize tagged placement JSON.</summary>
    public static WindowPlacement FromJson(string json)
    {
        var value = Native.DecodeValue(0, WindowJson.EncodeUtf8(json));
        return FromNative(value.PlacementRequest.Placement);
    }

    internal static WindowPlacement FromNative(NativePlacement value) => value.Kind == 0 ? Fill : new(value);
}

/// <summary>Platform-native display selection. Identifiers belong to their native platform. Stored requests are normalized in Rust.</summary>
public sealed class DisplayTarget
{
    internal NativeDisplayTarget SelectionValue { get; }
    internal NativeDisplayTarget Value { get; }
    private DisplayTarget(NativeDisplayTarget value, NativeDisplayTarget selectionValue)
    {
        Value = value;
        SelectionValue = selectionValue;
    }
    private static DisplayTarget Normalize(NativeDisplayTarget value)
    {
        Native.EnsureAbi(); var result = Native.NormalizeTarget(value);
        if (result.Code != 0) throw new WindowDataException("Invalid display target.");
        return new(result.Value, value);
    }
    private static DisplayTarget Canonical(NativeDisplayTarget value) => new(value, value);
    internal DisplayTarget Normalized() => SelectionValue.Equals(Value) ? this : Canonical(Value);
    /// <summary>The main display.</summary>
    public static DisplayTarget Main { get; } = Normalize(default);
    /// <summary>The display with greatest positive window overlap. Equal areas prefer center
    /// containment, then stable display order. Zero-sized windows use center containment alone.</summary>
    public static DisplayTarget ContainingWindow { get; } = Normalize(new() { Kind = 1 });
    /// <summary>The display containing a point in the supplied display coordinate space.</summary>
    public static DisplayTarget Point(double x, double y) => Normalize(new() { Kind = 2, X = x, Y = y });
    /// <summary>The display with this native display identifier; zero remains a valid identifier.</summary>
    public static DisplayTarget DisplayIdentifier(ulong identifier) => Normalize(new() { Kind = 3, Identifier = identifier });
    /// <summary>The display at a nonnegative index in deterministic display order.</summary>
    public static DisplayTarget OrderedIndex(long index) => Normalize(new() { Kind = 4, Index = index });
    /// <summary>Canonical tagged selection JSON.</summary>
    public string ToJson() => Native.ToJson(Value);
    /// <summary>Strictly parse and normalize tagged selection JSON.</summary>
    public static DisplayTarget FromJson(string json)
    {
        var value = Native.DecodeValue(1, WindowJson.EncodeUtf8(json));
        return FromNative(value.PlacementRequest.Display);
    }

    internal static DisplayTarget FromNative(NativeDisplayTarget value) => value.Kind switch
    {
        0 => Main,
        1 => ContainingWindow,
        _ => Canonical(value),
    };
}

/// <summary>Display area used by placement.</summary>
public enum DisplayArea
{
    /// <summary>Exclude system-reserved areas.</summary>
    Visible,
    /// <summary>Use the entire display rectangle.</summary>
    Full,
}
/// <summary>Direction in deterministic display order.</summary>
public enum DisplayCycleDirection
{
    /// <summary>Next display, wrapping at the end.</summary>
    Next,
    /// <summary>Previous display, wrapping at the beginning.</summary>
    Previous,
}

/// <summary>Immutable reusable placement request. Rust owns validation and normalization.</summary>
public sealed class WindowPlacementRequest
{
    private string? json;
    /// <summary>Normalized placement geometry.</summary>
    public WindowPlacement Placement { get; }
    /// <summary>Normalized display selection.</summary>
    public DisplayTarget Display { get; }
    /// <summary>Full or usable display area.</summary>
    public DisplayArea Area { get; }
    /// <summary>Finite nonnegative inset.</summary>
    public double Inset { get; }
    internal NativePlacementRequest Value => new() { Placement = Placement.Value, Display = Display.Value, Area = (uint)Area, Inset = Inset };
    /// <summary>Create a request. Default selection is the containing window's usable area.</summary>
    public WindowPlacementRequest(WindowPlacement placement, DisplayTarget? display = null, DisplayArea area = DisplayArea.Visible, double inset = 0)
        : this(placement, display, area, inset, validated: false) { }

    private WindowPlacementRequest(WindowPlacement placement, DisplayTarget? display, DisplayArea area, double inset, bool validated)
    {
        ArgumentNullException.ThrowIfNull(placement);
        Placement = placement; Display = display ?? DisplayTarget.ContainingWindow; Area = area;
        if (!validated)
        {
            Display = Display.Normalized();
            Native.EnsureAbi(); Inset = Native.NormalizeInset(inset);
            if (!Enum.IsDefined(area)) _ = Native.ToJson(Value);
        }
        else
        {
            Inset = inset;
        }
    }
    /// <summary>Canonical request JSON, also accepted by DesktopActions window-placement inputs.</summary>
    public string ToJson() => json ??= Native.ToJson(Value);
    /// <summary>Parse strict JSON in Rust before projecting canonical fields into managed values.</summary>
    public static WindowPlacementRequest FromJson(string json) => FromJsonUtf8(WindowJson.EncodeUtf8(json));
    /// <summary>Parse original UTF-8 bytes in Rust, including strict field and duplicate-key checks.</summary>
    public static WindowPlacementRequest FromJsonUtf8(ReadOnlySpan<byte> json)
    {
        var value = Native.DecodeValue(2, json).PlacementRequest;
        return new(WindowPlacement.FromNative(value.Placement), DisplayTarget.FromNative(value.Display),
            (DisplayArea)value.Area, value.Inset, validated: true);
    }
}

/// <summary>Immutable adjacent-display movement request, including the relative-position policy.</summary>
public sealed class WindowMoveRequest
{
    private string? json;
    /// <summary>Movement direction.</summary>
    public DisplayCycleDirection Direction => (DisplayCycleDirection)Value.Direction;
    /// <summary>Preserve relative position, or center while preserving size.</summary>
    public bool PreservesRelativePosition => Value.PreservesRelativePosition != 0;
    internal NativeMoveRequest Value { get; }
    /// <summary>Create a movement request with Rust validation.</summary>
    public WindowMoveRequest(DisplayCycleDirection direction, bool preservesRelativePosition = true)
        : this(new NativeMoveRequest
        {
            Direction = (uint)direction,
            PreservesRelativePosition = preservesRelativePosition ? 1u : 0u,
        })
    {
        Native.EnsureAbi();
        if (!Enum.IsDefined(direction)) _ = Native.ToJson(Value);
    }

    private WindowMoveRequest(NativeMoveRequest value) => Value = value;
    /// <summary>Canonical movement request JSON.</summary>
    public string ToJson() => json ??= Native.ToJson(Value);
    /// <summary>Strictly parse movement JSON and shared defaults.</summary>
    public static WindowMoveRequest FromJson(string json) => FromJsonUtf8(WindowJson.EncodeUtf8(json));
    /// <summary>Parse original UTF-8 movement JSON with the same Rust schema.</summary>
    public static WindowMoveRequest FromJsonUtf8(ReadOnlySpan<byte> json) => new(Native.DecodeValue(3, json).MovementRequest);
}
