// Each build uses just one profile and its explicit reference assemblies.
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;

#if NET30
using System.Xml;
#elif NET35
using System.Linq;
#elif NET45 || NET452
using System.Threading;
using System.Threading.Tasks;
#endif

public static class Profile
{
#if NET20
    public static bool Check()
    {
        List<int> values = new List<int>(new int[] { 7, 1, 3 });
        values.Sort();
        int? sum = values[0] + values[1] + values[2];
        return sum.HasValue && sum.Value == 11 && values[0] == 1 && values[2] == 7;
    }
#elif NET30
    public static bool Check()
    {
        // System.Runtime.Serialization 3.0, without starting a network listener.
        XmlDictionary words = new XmlDictionary();
        XmlDictionaryString word = words.Add("Seven");
        XmlDictionaryString found;
        return words.TryLookup(word.Key, out found) && found.Value == "Seven"
            && words.Add("Seven").Key == word.Key && !words.TryLookup("Other", out found);
    }
#elif NET35
    public static bool Check()
    {
        return Enumerable.Range(1, 5).Where(n => n % 2 == 1).Select(n => n * n).Sum() == 35;
    }
#elif NET40
    public static bool Check()
    {
        int calls = 0;
        var lazy = new Lazy<Tuple<int, string>>(delegate { calls++; return Tuple.Create(7, "Seven"); });
        return !lazy.IsValueCreated && lazy.Value.Item1 == 7 && lazy.Value.Item2 == "Seven" && calls == 1;
    }
#elif NET45
    public static bool Check()
    {
        IReadOnlyList<int> values = new List<int> { 5, 7 };
        Task<int> task = Task.FromResult(values[0] + values[1]);
        return task.IsCompleted && task.GetAwaiter().GetResult() == 12;
    }
#elif NET451
    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    private struct Pair
    {
        public byte Tag;
        public int Value;
    }

    public static bool Check()
    {
        return Marshal.SizeOf<Pair>() == 5 && Marshal.OffsetOf<Pair>("Value").ToInt32() == 1;
    }
#elif NET452
    private sealed class Block : SafeBuffer
    {
        public Block() : base(true)
        {
            SetHandle(Marshal.AllocHGlobal(4));
            Initialize(4UL);
        }

        protected override bool ReleaseHandle()
        {
            Marshal.FreeHGlobal(handle);
            return true;
        }
    }

    public static bool Check()
    {
        // Stream already had virtual methods. Require the 4.5.2 overrides.
        Type stream = typeof(UnmanagedMemoryStream);
        BindingFlags declared = BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly;
        Type[] args = { typeof(byte[]), typeof(int), typeof(int), typeof(CancellationToken) };
        if (stream.GetMethod("ReadAsync", declared, null, args, null) == null ||
            stream.GetMethod("WriteAsync", declared, null, args, null) == null ||
            stream.GetMethod("FlushAsync", declared, null, new Type[] { typeof(CancellationToken) }, null) == null)
            return false;
        using (Block memory = new Block())
        using (UnmanagedMemoryStream io = new UnmanagedMemoryStream(memory, 0, 4, FileAccess.ReadWrite))
        {
            byte[] result = new byte[4];
            io.WriteAsync(new byte[] { 1, 7, 2, 9 }, 0, 4, CancellationToken.None).GetAwaiter().GetResult();
            io.FlushAsync(CancellationToken.None).GetAwaiter().GetResult();
            io.Position = 0;
            return io.ReadAsync(result, 0, 4, CancellationToken.None).GetAwaiter().GetResult() == 4
                && result[0] == 1 && result[1] == 7 && result[2] == 2 && result[3] == 9;
        }
    }
#elif NET46
    public static bool Check()
    {
        int[] empty = Array.Empty<int>();
        return empty.Length == 0 && Object.ReferenceEquals(empty, Array.Empty<int>())
            && String.Equals(FormattableString.Invariant($"Seven {7.25:F2}"), "Seven 7.25");
    }
#else
#error Select a framework profile.
#endif
}
