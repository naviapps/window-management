namespace NaviApps.WindowManagement;

/// <summary>Why a window hit test produced no matching snapshot.</summary>
public enum WindowHitTestMissReason
{
    /// <summary>The native window source could not be read.</summary>
    SourceUnavailable,
    /// <summary>No eligible window containing the point matched the filter.</summary>
    NoMatchingWindowAtPoint,
}

/// <summary>A captured snapshot or the reason no window matched.</summary>
public sealed record WindowHitTestResult
{
    private WindowHitTestResult(WindowSnapshot? snapshot, WindowHitTestMissReason? missReason)
    {
        Snapshot = snapshot;
        MissReason = missReason;
    }

    /// <summary>The matching snapshot when the hit test succeeds.</summary>
    public WindowSnapshot? Snapshot { get; }

    /// <summary>The reason the hit test returned no matching snapshot.</summary>
    public WindowHitTestMissReason? MissReason { get; }

    /// <summary>Create a successful hit result from a captured snapshot.</summary>
    public static WindowHitTestResult Hit(WindowSnapshot snapshot)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        return new(snapshot, null);
    }

    /// <summary>Create a miss with a known reason.</summary>
    public static WindowHitTestResult Miss(WindowHitTestMissReason reason)
    {
        if (!Enum.IsDefined(reason)) throw new ArgumentOutOfRangeException(nameof(reason));
        return new(null, reason);
    }

    internal static WindowHitTestResult FirstMatch(
        Func<int> readCount, Func<int, IEnumerable<WindowSnapshot>> matchingWindows)
    {
        int count;
        try
        {
            count = readCount();
        }
        catch (WindowOperationException failure)
            when (failure.Code is WindowOperationError.NativeFailure or WindowOperationError.Unavailable)
        {
            return Miss(WindowHitTestMissReason.SourceUnavailable);
        }

        var snapshot = matchingWindows(count).FirstOrDefault();
        return snapshot is null ? Miss(WindowHitTestMissReason.NoMatchingWindowAtPoint) : Hit(snapshot);
    }
}

internal static class WindowSnapshotProjection
{
    internal static IEnumerable<WindowSnapshot> Matching<T>(
        int count, Func<int, T> read, Func<T, WindowIdentity> identity, Func<T, WindowSnapshot> project,
        WindowSnapshotFilter? filter, Func<WindowIdentity, string?>? resolveOwnerApplicationIdentifier)
    {
        for (var index = 0; index < count; index++)
        {
            var candidate = read(index);
            if (filter is null || filter.IncludesCandidate(identity(candidate), resolveOwnerApplicationIdentifier))
                yield return project(candidate);
        }
    }
}
