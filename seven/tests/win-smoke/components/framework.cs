// .NET Framework 4.x console smoke test. Only mscorlib is required.
using System;
using System.Collections.Generic;
using System.Globalization;

internal static class FrameworkProbe
{
    static int Main()
    {
        try
        {
            var values = new List<int> { 9, 2, 7 };
            values.Sort();
            string actual = string.Format(CultureInfo.InvariantCulture, "{0}-{1}-{2}",
                                          values[0], values[1], values[2]);
            if (actual != "2-7-9" || Environment.Version.Major < 4)
            {
                Console.WriteLine("SEVEN_DOTNET4_FAIL result={0} version={1}", actual, Environment.Version);
                return 20;
            }
            string runtime = Type.GetType("Mono.Runtime") != null ? "Mono" : "CLR";
            Console.WriteLine("SEVEN_DOTNET4_OK runtime={0} version={1} bits={2} result={3}",
                              runtime, Environment.Version, IntPtr.Size * 8, actual);
            return 0;
        }
        catch (Exception error)
        {
            Console.WriteLine("SEVEN_DOTNET4_FAIL error={0}", error.GetType().Name);
            return 21;
        }
    }
}
