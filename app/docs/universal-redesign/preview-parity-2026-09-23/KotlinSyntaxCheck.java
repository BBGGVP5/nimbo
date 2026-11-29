import java.nio.file.*;
import java.util.*;
import org.jetbrains.kotlin.cli.jvm.compiler.*;
import org.jetbrains.kotlin.config.CompilerConfiguration;
import org.jetbrains.kotlin.com.intellij.openapi.util.Disposer;
import org.jetbrains.kotlin.com.intellij.psi.*;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.*;
public class KotlinSyntaxCheck {
  public static void main(String[] args) throws Exception {
    var disposable = Disposer.newDisposable();
    try {
      var env = KotlinCoreEnvironment.createForProduction(disposable, new CompilerConfiguration(), EnvironmentConfigFiles.JVM_CONFIG_FILES);
      var factory = new KtPsiFactory(env.getProject(), false);
      int count = 0, errors = 0;
      try (var files = Files.walk(Path.of(args[0]))) {
        for (var path : files.filter(p -> p.toString().endsWith(".kt")).toList()) {
          var text = Files.readString(path).replace("\uFEFF", "").replace("\r\n", "\n");
          var file = factory.createFile(path.getFileName().toString(), text);
          for (var error : PsiTreeUtil.collectElementsOfType(file, PsiErrorElement.class)) {
            int line = 1 + (int)text.substring(0, error.getTextOffset()).chars().filter(c -> c == '\n').count();
            System.out.println(path + ":" + line + " " + error.getErrorDescription()); errors++;
          }
          count++;
        }
      }
      System.out.println("Kotlin PSI syntax: " + count + " files, " + errors + " errors (not type checking or runtime verification)");
      if (errors > 0) System.exit(1);
    } finally { Disposer.dispose(disposable); }
  }
}
