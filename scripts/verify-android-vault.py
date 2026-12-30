"""Run AccountVault on a host JVM with simulated Android storage, never device data."""
import os
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
lib = next((Path.home()/".gradle/wrapper/dists/gradle-8.9-bin").glob("*/gradle-8.9/lib"))
java = Path(os.environ["JAVA_HOME"])/"bin/java.exe"
source = (root/"src-tauri/gen/android/app/src/main/java/com/slumber999/jmcomic_shelf/AccountVault.kt").read_text(encoding="utf8")
source = source[source.index("import java.io.File"):].replace("@Keep", "")
# Replace Android provider bindings only. Exercise the real reset loops and JDK AES-GCM.
source = source.replace('KeyStore.getInstance("AndroidKeyStore").apply { load(null) }', "fakeStore")
start = source.index('KeyGenerator.getInstance("AES", "AndroidKeyStore")')
end = source.index("        }\n        val cipher", start)
source = source[:start] + 'KeyGenerator.getInstance("AES").run { init(256); generateKey().also { keys[alias]=it } }\n' + source[end:]
source += """
class Context(val noBackupFilesDir: File)
class AtomicFile(val baseFile: File) {
    fun readFully() = baseFile.readBytes()
    fun startWrite() = baseFile.outputStream()
    fun finishWrite(stream: java.io.OutputStream) = stream.close()
    fun failWrite(stream: java.io.OutputStream) = stream.close()
}
val keys = mutableMapOf<String, SecretKey>()
object fakeStore {
    var fail = false
    fun getKey(alias: String, unused: Nothing?) = keys[alias]
    fun containsAlias(alias: String) = keys.containsKey(alias)
    fun deleteEntry(alias: String) { check(!fail); keys.remove(alias) }
}
fun main() {
    val dir = File("private").apply { check(mkdir()) }
    val context = Context(dir)
    val empty = byteArrayOf()
    val other = listOf("overview","gallery","index","settings","history","temporary","downloads")
    other.forEach { File(dir,it).writeText(it) }
    val names = listOf("sessions.v1","models.v1")
    val access = listOf(AccountVault::access,AccountVault::aiAccess)
    val reset = listOf(AccountVault::resetSessions,AccountVault::resetModels)
    for(i in 0..1) access[i](context,names[i].toByteArray())
    for(i in 0..1) {
        val file = File(dir,names[i])
        val alias = "refine."+names[i]
        val peer = File(dir,names[1-i])
        val before = peer.readBytes()
        check(runCatching { reset[i](context,peer.name.toByteArray()) }.isFailure)
        for(scenario in 0..2) {
            if(scenario==0) keys.remove(alias)
            if(scenario==1) file.writeBytes(ByteArray(40))
            if(scenario<2) check(runCatching { access[i](context,empty) }.isFailure)
            check(file.exists())
            val copies = listOf(".bak",".new").map { File(dir,names[i]+it) }
            copies.forEach { it.writeBytes(file.readBytes()) }
            if(scenario==2) {
                fakeStore.fail=true
                check(runCatching { reset[i](context,empty) }.isFailure)
                fakeStore.fail=false
            }
            repeat(2) { reset[i](context,empty) }
            check(!file.exists() && copies.none { it.exists() } && alias !in keys)
            check(access[i](context,empty).isEmpty())
            check(peer.readBytes().contentEquals(before))
            check(String(access[1-i](context,empty))==names[1-i])
            other.forEach { check(File(dir,it).readText()==it) }
            access[i](context,names[i].toByteArray())
            check(String(access[i](context,empty))==names[i])
            check(!file.readBytes().contentEquals(names[i].toByteArray()))
        }
    }
    println("PASS JVM simulated vault loss, corruption, backup cleanup, retry, peer isolation and AES-GCM recreation")
}
"""
with tempfile.TemporaryDirectory(dir=root/"src-tauri/target") as temp:
    Path(temp,"Check.kt").write_text(source,encoding="utf8")
    stdlib = next(lib.glob("kotlin-stdlib-1*.jar"))
    subprocess.run([java,"-cp",str(lib/"*"),"org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                    "-no-stdlib","-no-reflect","-classpath",stdlib,"-d","classes","Check.kt"],cwd=temp,check=True)
    subprocess.run([java,"-cp","classes"+os.pathsep+str(stdlib),"CheckKt"],cwd=temp,check=True)
