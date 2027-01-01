#include "update.h"
#include <QApplication>
#include <QDesktopServices>
#include <QDir>
#include <QEventLoop>
#include <QFileInfo>
#include <QMessageBox>
#include <QProcess>
#include <QProgressDialog>
#include <QPushButton>
#include <QStandardPaths>
#include <QSysInfo>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>

namespace Updates {
unsigned target(bool local, bool system, const QString &distribution) {
    if (local && !system)
        return SoviaPortable;
    if (!system || local)
        return 0;
    if (distribution == "debian" || distribution == "ubuntu" || distribution == "linuxmint" ||
        distribution == "pop" || distribution == "kali")
        return SoviaDeb;
    if (distribution == "fedora" || distribution.startsWith("opensuse") ||
        distribution == "rhel" || distribution == "rocky" || distribution == "almalinux")
        return SoviaRpm;
    if (distribution == "arch" || distribution == "manjaro" || distribution == "endeavouros")
        return SoviaArch;
    return 0;
}

namespace {
struct Transfer {
    SoviaUpdate *task;
    bool keep = false;
    ~Transfer() { sovia_update_finish(task, keep); }
};

bool run(const QString &program, const QStringList &arguments, const QString &workingDirectory) {
    QProcess process;
    QProcessEnvironment environment = QProcessEnvironment::systemEnvironment();
    environment.insert("PATH", "/usr/bin:/bin");
    for (auto *key : {"BASH_ENV", "ENV", "TAR_OPTIONS", "GZIP"})
        environment.remove(key);
    process.setProcessEnvironment(environment);
    process.setWorkingDirectory(workingDirectory);
    QEventLoop loop;
    QTimer timeout;
    timeout.setSingleShot(true);
    QObject::connect(&process, &QProcess::finished, &loop, &QEventLoop::quit);
    QObject::connect(&process, &QProcess::errorOccurred, &loop, &QEventLoop::quit);
    QObject::connect(&timeout, &QTimer::timeout, &loop, &QEventLoop::quit);
    timeout.start(90000);
    process.start(program, arguments, QIODevice::ReadOnly);
    if (process.state() != QProcess::NotRunning)
        loop.exec();
    if (process.state() != QProcess::NotRunning) {
        process.kill();
        process.waitForFinished(2000);
        return false;
    }
    return process.error() == QProcess::UnknownError && process.exitStatus() == QProcess::NormalExit &&
           process.exitCode() == 0;
}

// Only the signed archive for an existing per-user install can reach this path.
// No system writes, shell interpolation or privilege elevation.
bool updateLocal(const QString &archive, const QString &data) {
    QTemporaryDir directory(data + "/.sovushka-next-XXXXXX");
    if (!directory.isValid() || !run("/usr/bin/tar", {"--extract", "--gzip", "--file", archive,
                    "--no-same-owner", "--no-same-permissions"}, directory.path()))
        return false;
    const auto source = directory.filePath("Sovushka-SteamOS-x86_64");
    return run("/bin/bash", {"./Install.sh", "--update"}, source);
}

void failed(QWidget *parent, const QString &reason, const QUrl &page) {
    QMessageBox error(QMessageBox::Warning, "Sovushka Cursor", "Sovushka wasn’t updated.",
                      QMessageBox::Close, parent);
    error.setInformativeText(reason + " Your current version is still running.");
    auto *open = error.addButton("Open release page", QMessageBox::ActionRole);
    error.exec();
    if (error.clickedButton() == open)
        QDesktopServices::openUrl(page);
}

void download(QWidget *parent, const QString &version, unsigned kind, const QString &data, const QUrl &page) {
    const auto executable = QCoreApplication::applicationFilePath();
    Transfer request{sovia_update_start(version.toLatin1().constData(), kind)};
    if (!request.task)
        return failed(parent, "Could not start the update.", page);
    QProgressDialog progress("Verifying release signature…", "Cancel", 0, 100, parent);
    progress.setWindowTitle("Sovushka " + version);
    progress.setWindowModality(Qt::ApplicationModal);
    progress.setMinimumDuration(0);
    progress.setAutoClose(false);
    progress.setAutoReset(false);
    progress.setValue(0);
    progress.show();
    int state = 0;
    QTimer tick;
    QEventLoop loop;
    QObject::connect(&progress, &QProgressDialog::canceled, &loop, &QEventLoop::quit);
    QObject::connect(&tick, &QTimer::timeout, &loop, [&] {
        state = sovia_update_poll(request.task);
        if (state < 0 || state == 100) {
            loop.quit();
        } else if (state > 0) {
            progress.setLabelText(state == 99 ? "Verifying download…" : "Downloading update…");
            progress.setValue(state);
        }
    });
    tick.start(200);
    loop.exec();
    tick.stop();
    if (progress.wasCanceled() || (state >= 0 && state < 100))
        return;
    if (state < 0) {
        progress.hide();
        return failed(parent, QString::fromUtf8(sovia_update_error(request.task)), page);
    }
    const auto path = QString::fromUtf8(sovia_update_path(request.task));
    if (path.isEmpty())
        return failed(parent, "The verified package is missing.", page);
    if (kind == SoviaPortable) {
        progress.setCancelButton(nullptr);
        progress.setLabelText("Testing and installing Sovushka for this account…");
        progress.setRange(0, 0);
        bool success = updateLocal(path, data);
        progress.hide();
        if (!success)
            return failed(parent, "The per-user installer could not finish.", page);
        if (QProcess::startDetached(executable, {"--restart"}))
            QCoreApplication::quit();
        else
            QMessageBox::information(parent, "Sovushka Cursor",
                "The update is installed. Quit and reopen Sovushka from the application menu.");
        return;
    }
    progress.hide();
    // System packages remain under the user's desktop software manager.
    const bool opened = QDesktopServices::openUrl(QUrl::fromLocalFile(path));
    request.keep = true;
    QMessageBox ready(QMessageBox::Information, "Sovushka Cursor",
                      opened ? "Your verified package is open." : "Your verified package is ready.",
                      QMessageBox::Close, parent);
    ready.setInformativeText("Finish installing with your software manager, then restart Sovushka. "
                             "If an archive viewer opened, use the package in this folder instead.");
    auto *folder = ready.addButton("Show in folder", QMessageBox::ActionRole);
    ready.setDetailedText(path);
    ready.exec();
    if (ready.clickedButton() == folder)
        QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(path).absolutePath()));
}
} // namespace

void offer(QWidget *parent, const QString &version, const QUrl &releasePage) {
    const QString data = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation);
    const auto program = QCoreApplication::applicationFilePath();
    const QString local = data + "/sovushka-cursor";
    const bool installed = program == local + "/Sovushka" && QFileInfo(local + "/.sovushka-local").isFile();
    const auto kind = target(installed, program == "/usr/bin/sovushka", QSysInfo::productType());
    QMessageBox box(QMessageBox::Information, "Sovushka Cursor", "Sovushka " + version + " is available.",
                    QMessageBox::NoButton, parent);
    if (kind == SoviaPortable) {
        box.setInformativeText("Download and verify the signed update, test it, then replace your "
                               "per-user copy and restart Sovushka. Your preferences will be kept.");
    } else if (kind) {
        const auto format = kind == SoviaDeb ? "DEB" : kind == SoviaRpm ? "RPM" : "Arch";
        box.setInformativeText(QString("Download and verify the %1 package. Your desktop will open it "
                                      "so you can approve installation in your software manager.").arg(format));
    } else {
        box.setInformativeText("Choose the right package for this installation on the release page.");
    }
    auto *later = box.addButton("Later", QMessageBox::RejectRole);
    auto *open = box.addButton("Open release page", QMessageBox::ActionRole);
    auto *update = kind ? box.addButton("Update now", QMessageBox::AcceptRole) : nullptr;
    box.setDefaultButton(later);
    box.exec();
    if (box.clickedButton() == open)
        QDesktopServices::openUrl(releasePage);
    else if (update && box.clickedButton() == update)
        download(parent, version, kind, data, releasePage);
}
} // namespace Updates
