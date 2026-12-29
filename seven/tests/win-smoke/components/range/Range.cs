// Two independent PE entry points, targeting v2.0.50727 and v4.0.30319.
using System;
using System.IO;
using System.Reflection;

internal static class Range
{
#if CLR2
    const int Target = 2;
    const string Metadata = "v2.0.50727";
    static readonly string[] Profiles = { "20", "30", "35" };
#elif CLR4
    const int Target = 4;
    const string Metadata = "v4.0.30319";
    static readonly string[] Profiles = { "40", "45", "451", "452", "46" };
#else
#error Select CLR2 or CLR4.
#endif

    static bool References(Assembly image, string name, string version)
    {
        foreach (AssemblyName item in image.GetReferencedAssemblies())
            if (item.Name == name && item.Version.ToString() == version) return true;
        return false;
    }

    static void Verify(Assembly image)
    {
        if (image.ImageRuntimeVersion != Metadata || !References(image, "mscorlib", Target + ".0.0.0"))
            throw new BadImageFormatException("Unexpected CLR metadata.");
    }

    static int Main()
    {
        int failed = 0;
        try
        {
            Verify(Assembly.GetExecutingAssembly());
            if (Environment.Version.Major < Target)
                throw new NotSupportedException("The active CLR is older than the target.");
            Console.WriteLine("SEVEN_NET_CLR{0}_BEGIN target={1} engine={2} runtime={3} bits={4}",
                Target, Metadata, Type.GetType("Mono.Runtime") != null ? "Mono" : "CLR",
                Environment.Version, IntPtr.Size * 8);
            foreach (string id in Profiles)
            {
                try
                {
                    string name = "net" + id;
                    string file = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, name + ".dll");
                    if (!File.Exists(file)) throw new FileNotFoundException(name);
                    Assembly image = Assembly.LoadFrom(file);
                    Verify(image);
                    if (image.GetName().Name != name ||
                        (id == "30" && !References(image, "System.Runtime.Serialization", "3.0.0.0")) ||
                        (id == "35" && !References(image, "System.Core", "3.5.0.0")))
                        throw new BadImageFormatException(name);
                    MethodInfo check = image.GetType("Profile", true).GetMethod("Check");
                    if (!(bool)check.Invoke(null, null)) throw new InvalidOperationException("Wrong API result.");
                    Console.WriteLine("SEVEN_NET{0}_OK", id);
                }
                catch (Exception ex)
                {
                    failed++;
                    Exception cause = ex.GetBaseException();
                    Console.WriteLine("SEVEN_NET{0}_FAIL {1} {2}", id, cause.GetType().Name, cause.Message);
                }
            }
        }
        catch (Exception ex)
        {
            Console.WriteLine("SEVEN_NET_CLR{0}_FAIL {1} {2}", Target, ex.GetType().Name, ex.Message);
            return 20;
        }
        if (failed != 0) return failed;
        Console.WriteLine("SEVEN_NET_CLR{0}_OK", Target);
        return 0;
    }
}
