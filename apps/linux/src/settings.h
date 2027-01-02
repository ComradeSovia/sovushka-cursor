#pragma once
#include "field.h"
#include "services.h"
#include <QCheckBox>
#include <QFormLayout>
#include <QLabel>
#include <QMenu>
#include <QPointer>
#include <QPushButton>
#include <QSettings>
#include <QSpinBox>
#include <QSystemTrayIcon>
#include <QVBoxLayout>
#include <QWidget>

class Settings final : public QWidget {
    bool wayland;
    bool hyprland;
    bool gnome;
    QSettings config;
    Style style;
    Field *preview;
    QPointer<Field> fullPreview;
    QSpinBox *heightBox, *ballBox;
    QCheckBox *ball, *effects, *reactions, *stories;
    QPushButton *live, *baked, *toggle, *commands, *hover, *compactPreview;
    QVBoxLayout *right, *footer;
    QLabel *notice, *modeNote, *help;
    QSystemTrayIcon tray;
    QMenu menu;
    std::unique_ptr<DesktopServices> services;
    QAction *action;
    Animation animation;
    std::unique_ptr<Desktop> desktop;
    unsigned session = 0;
    bool restoring = false;
    bool relaunch = false;
    bool canHide() const;
    QSpinBox *dimension(QFormLayout *, const QString &, int, int);
    void restore(bool defaults);
    void change();
    void follow();
    void following();
    void stop(QString reason = {});
    void previewPointer();
    void explain(const QString &message);
    void closeEvent(QCloseEvent *) override;
    void resizeEvent(QResizeEvent *) override;
    void changeEvent(QEvent *) override;

public:
    static Style preferences();
    void enableRelaunch() { relaunch = true; }
    void showSettings();
    void startAtLogin();
    explicit Settings(bool isWayland);
    ~Settings() override;
};
