#include <QPushButton>
#include "services.h"
#include "update.h"
#include <QApplication>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QMessageBox>
#include <QNetworkReply>
#include <QSaveFile>
#include <QStandardPaths>

extern "C" const char *sovia_release_url();
extern "C" int sovia_check_location(const char *location, char version[33]);
extern "C" void sovia_owl_mask(size_t side, unsigned char *alpha);

namespace {
constexpr auto marker = "X-Sovushka-Cursor=true\n";
const QUrl releasePage(QString::fromLatin1(sovia_release_url()));
}

QString DesktopServices::loginPath() {
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) +
           "/autostart/work.sovia.Sovushka.desktop";
}

QByteArray DesktopServices::entry(const QString &executable) {
    if (!QDir::isAbsolutePath(executable) || executable.contains('\n') ||
        executable.contains('\r') || executable.contains(QChar::Null))
        return {};
    // The desktop file parser processes backslash escapes before Exec
    // quoting. A literal percent is doubled to avoid field codes.
    QString quoted;
    for (QChar c : executable) {
        if (c == '%' || c == '"' || c == '\\' || c == '$' || c == '\x60')
            quoted += c == '%' ? '%' : '\\';
        quoted += c;
    }
    quoted.replace("\\", "\\\\");
    // GIO looks for the first word on disk before decoding percent escapes.
    const auto prefix = executable.contains('%') ? "Exec=/usr/bin/env \"" : "Exec=\"";
    return QByteArray("[Desktop Entry]\nType=Application\nName=Sovushka Cursor\n"
                      "Icon=work.sovia.Sovushka\nTerminal=false\n") +
           marker + prefix + quoted.toUtf8() + "\" --login\n";
}

bool DesktopServices::atLogin() {
    QFile file(loginPath());
    if (!file.open(QIODevice::ReadOnly))
        return false;
    auto data = entry(QCoreApplication::applicationFilePath());
    return !data.isEmpty() && file.read(data.size() + 1) == data;
}

bool DesktopServices::setLogin(bool enabled) {
    const auto path = loginPath();
    const QFileInfo target(path);
    if (target.isSymLink())
        return false;
    QFile existing(path);
    if (existing.exists()) {
        if (!existing.open(QIODevice::ReadOnly) || !existing.read(2048).contains(marker))
            return false;
        existing.close();
    }
    if (!enabled)
        return !existing.exists() || existing.remove();
    const auto data = entry(QCoreApplication::applicationFilePath());
    if (data.isEmpty() || !QDir().mkpath(target.absolutePath()))
        return false;
    QSaveFile file(path);
    return file.open(QIODevice::WriteOnly) && file.write(data) == data.size() && file.commit();
}

DesktopServices::DesktopServices(QWidget *parent, QSettings &settings, QSystemTrayIcon &icon,
                                 QMenu &menu, QPushButton *options)
    : config(settings), tray(icon), panel(parent), button(options) {
    auto *choices = new QMenu(button);
    button->setMenu(choices);
    login = new QAction("Start at login", this);
    check = new QAction("Check for updates…", this);
    reminders = new QAction("Notify me about updates", this);
    login->setObjectName("startAtLogin");
    check->setObjectName("checkUpdates");
    reminders->setObjectName("updateReminders");
    login->setCheckable(true);
    reminders->setCheckable(true);
    for (auto *m : {choices, &menu}) {
        m->addAction(login);
        m->addSeparator();
        m->addAction(check);
        m->addAction(reminders);
        connect(m, &QMenu::aboutToShow, this, &DesktopServices::refresh);
    }
    connect(login, &QAction::triggered, this, [this](bool on) {
        if (!setLogin(on)) {
            QMessageBox::information(panel, "Sovushka Cursor",
                "Could not change the login shortcut. Check the autostart folder in your user settings.");
        }
        refresh();
    });
    connect(check, &QAction::triggered, this, [this] {
        if (available.isEmpty())
            fetch(true);
        else {
            prompt(1, available);
            mark();
        }
    });
    connect(reminders, &QAction::triggered, this, [this](bool on) {
        config.setValue("updateReminders", on);
        config.sync();
        if (on) {
            hourly.start();
            periodic();
        } else {
            hourly.stop();
            mark();
        }
    });
    connect(&tray, &QSystemTrayIcon::messageClicked, this, [this] {
        if (!available.isEmpty())
            check->trigger();
    });
    hourly.setInterval(3600000);
    hourly.setTimerType(Qt::VeryCoarseTimer);
    connect(&hourly, &QTimer::timeout, this, &DesktopServices::periodic);
    refresh();
    updateIcon();
    if (reminders->isChecked()) {
        hourly.start();
        QTimer::singleShot(0, this, &DesktopServices::periodic);
    }
}

void DesktopServices::updateIcon() {
    // Desktop themes may provide their own symbolic panel icon.
    auto ink = qApp->palette().color(QPalette::WindowText);
    QIcon icon;
    for (int side : {16, 20, 24, 32, 48, 64}) {
        QByteArray alpha(side * side, 0);
        sovia_owl_mask(size_t(side), reinterpret_cast<unsigned char *>(alpha.data()));
        QImage bitmap(side, side, QImage::Format_ARGB32);
        for (int i = 0; i < side * side; ++i) {
            ink.setAlpha(static_cast<unsigned char>(alpha[i]));
            bitmap.setPixelColor(i % side, i / side, ink);
        }
        icon.addPixmap(QPixmap::fromImage(bitmap));
    }
    icon.setIsMask(true);
    tray.setIcon(QIcon::fromTheme("work.sovia.Sovushka-symbolic", icon));
}

void DesktopServices::refresh() {
    login->setChecked(atLogin());
    reminders->setChecked(config.value("updateReminders", false).toBool());
}

void DesktopServices::periodic() {
    qint64 elapsed = QDateTime::currentSecsSinceEpoch() - config.value("lastUpdateCheck", 0).toLongLong();
    if (reminders->isChecked() && (elapsed < 0 || elapsed >= 86400))
        fetch(false);
}

int DesktopServices::release(const QByteArray &location, QString &version) {
    char text[33] = {};
    int status = location.contains('\0') ? -1 : sovia_check_location(location.constData(), text);
    version = QString::fromLatin1(text);
    return status;
}

void DesktopServices::mark(QString version) {
    available = std::move(version);
    button->setText(available.isEmpty() ? "Options" : "Options •");
    check->setText(!available.isEmpty() ? QString("Version %1 available…").arg(available)
                                        : checking ? "Checking for updates…" : "Check for updates…");
}

void DesktopServices::fetch(bool interactive) {
    if (showingUpdate)
        return;
    manual |= interactive;
    if (checking)
        return;
    if (!network)
        network = new QNetworkAccessManager(this);
    checking = true;
    mark();
    config.setValue("lastUpdateCheck", QDateTime::currentSecsSinceEpoch());
    QNetworkRequest head(releasePage);
    head.setTransferTimeout(15000);
    head.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::ManualRedirectPolicy);
    head.setAttribute(QNetworkRequest::CookieLoadControlAttribute, QNetworkRequest::Manual);
    head.setAttribute(QNetworkRequest::CookieSaveControlAttribute, QNetworkRequest::Manual);
    head.setAttribute(QNetworkRequest::AuthenticationReuseAttribute, QNetworkRequest::Manual);
    auto *reply = network->head(head);
    connect(reply, &QNetworkReply::finished, this, [this, reply] {
        checking = false;
        const bool show = manual;
        manual = false;
        reply->deleteLater();
        mark();
        if (!show && !reminders->isChecked())
            return;
        int code = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        QString version;
        int result = reply->error() == QNetworkReply::NoError && code >= 300 && code < 400
            ? release(reply->rawHeader("Location"), version) : -1;
        if (show) {
            prompt(result, version);
        } else if (result > 0) {
            mark(version);
            if (tray.isVisible() && tray.supportsMessages())
                tray.showMessage("Sovushka Cursor", "Version " + version + " is available. Click to review.");
        }
    });
}

void DesktopServices::prompt(int result, const QString &version) {
    if (showingUpdate)
        return;
    if (result > 0) {
        showingUpdate = true;
        Updates::offer(panel, version, releasePage);
        showingUpdate = false;
        return;
    }
    if (result == 0) {
        QMessageBox::information(panel, "Sovushka Cursor", "Sovushka Cursor is up to date.");
        return;
    }
    QString text = "Could not check for updates. Check your connection.";
    QMessageBox box(QMessageBox::Information, "Sovushka Cursor", text, QMessageBox::NoButton, panel);
    auto *later = box.addButton("Close", QMessageBox::RejectRole);
    auto *download = box.addButton("Open download page", QMessageBox::AcceptRole);
    box.setDefaultButton(later);
    box.exec();
    if (box.clickedButton() == download)
        QDesktopServices::openUrl(releasePage);
}
