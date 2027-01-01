#pragma once
#include <QAction>
#include <QMenu>
#include <QNetworkAccessManager>
#include <QPushButton>
#include <QSettings>
#include <QSystemTrayIcon>
#include <QTimer>

class DesktopServices final : public QObject {
    QSettings &config;
    QSystemTrayIcon &tray;
    QWidget *panel;
    QAction *login, *check, *reminders;
    QPushButton *button;
    QNetworkAccessManager *network = nullptr;
    QTimer hourly;
    bool checking = false, manual = false, showingUpdate = false;
    QString available;
    void refresh();
    void periodic();
    void fetch(bool interactive);
    void prompt(int status, const QString &version);
    void mark(QString version = {});

public:
    DesktopServices(QWidget *parent, QSettings &config, QSystemTrayIcon &tray, QMenu &menu, QPushButton *options);
    static bool atLogin();
    static bool setLogin(bool enabled);
    static QString loginPath();
    static QByteArray entry(const QString &executable);
    static int release(const QByteArray &location, QString &version);
    void updateIcon();
};
