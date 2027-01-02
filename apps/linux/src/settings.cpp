#include "settings.h"
#include <QApplication>
#include <QCloseEvent>
#include <QButtonGroup>
#include <QHBoxLayout>
#include <QScrollArea>
#include <QSlider>
#include <QVBoxLayout>

namespace {
const char theme[] = R"(
QWidget#settings, QWidget#form, QScrollArea { background: palette(window); color: palette(window-text); }
QLabel, QCheckBox { color: palette(window-text); background: transparent; font-size: 15px; }
QLabel#title { font-size: 26px; font-weight: 700; }
QLabel#note { font-size: 13px; color: palette(window-text); }
QLabel#help { font-size: 13px; color: palette(text); }
QCheckBox { min-height: 30px; }
QPushButton { background: palette(button); color: palette(button-text); border-radius: 9px;
              padding: 9px 14px; font-size: 14px; font-weight: 600; border: 2px solid transparent; }
QPushButton:hover { background: palette(midlight); }
QPushButton:pressed { background: palette(mid); }
QPushButton:checked, QPushButton#primary { background: palette(highlight); color: palette(highlighted-text); }
QPushButton:checked:hover, QPushButton#primary:hover { background: palette(highlight); }
QPushButton#link { background: transparent; padding: 6px; color: palette(window-text); font-size: 13px; }
QPushButton#link:hover { background: palette(midlight); }
QPushButton#fullPreview { background: palette(window); color: palette(text); border: 1px solid palette(mid); padding: 11px 22px; }
QPushButton#fullPreview:hover { background: palette(midlight); }
QPushButton#options { padding: 6px 21px 6px 9px; font-size: 13px; }
QPushButton:focus, QPushButton#fullPreview:focus { border: 2px solid palette(highlight); }
QSpinBox { background: palette(base); color: palette(text); border: 1px solid palette(mid);
           border-radius: 6px; padding: 5px 7px; font-size: 14px; min-width: 67px; }
QSpinBox:focus { border-color: palette(highlight); }
QSlider { min-height: 24px; min-width: 64px; }
QSlider::groove:horizontal { height: 5px; background: palette(mid); border-radius: 2px; }
QSlider::sub-page:horizontal { background: palette(highlight); border-radius: 2px; }
QSlider::handle:horizontal { width: 16px; height: 16px; margin: -7px 0; border-radius: 9px;
                             border: 1px solid palette(mid); background: white; }
QSlider::handle:horizontal:focus { border: 2px solid palette(highlight); }
QFrame#rule { background: palette(mid); max-height: 1px; min-height: 1px; }
)";

// Some platform palettes use the same color for Mid and Window.
QColor track(const QPalette &palette) {
    const QColor mid = palette.mid().color();
    const QColor paper = palette.window().color();
    if (qAbs(mid.lightness() - paper.lightness()) >= 32)
        return mid;
    const QColor ink = palette.windowText().color();
    return QColor((paper.red() * 3 + ink.red()) / 4, (paper.green() * 3 + ink.green()) / 4,
                  (paper.blue() * 3 + ink.blue()) / 4);
}

QString currentTheme() {
    return QString::fromLatin1(theme).replace("palette(mid)", track(qApp->palette()).name());
}

// Keep native keyboard navigation and accessibility, with visible off states
// on both dark Plasma themes and the minimal Steam desktop palette.
class Switch final : public QCheckBox {
public:
    explicit Switch(QString label) : QCheckBox(label) { setCursor(Qt::PointingHandCursor); }
    QSize sizeHint() const override { return {fontMetrics().horizontalAdvance(text()) + 59, 32}; }
    bool hitButton(const QPoint &point) const override { return rect().contains(point); }
    void paintEvent(QPaintEvent *) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const int cy = height() / 2;
        p.setPen(Qt::NoPen);
        p.setBrush(isChecked() ? palette().highlight().color() : track(palette()));
        p.drawRoundedRect(QRect(3, cy - 10, 36, 20), 10, 10);
        p.setBrush(isChecked() ? palette().highlightedText().color() : QColor(Qt::white));
        p.drawEllipse(QPoint(isChecked() ? 29 : 13, cy), 8, 8);
        if (hasFocus()) {
            p.setPen(QPen(palette().highlight(), 1.5));
            p.setBrush(Qt::NoBrush);
            p.drawRoundedRect(QRect(1, cy - 12, 40, 24), 12, 12);
        }
        p.setPen(palette().color(QPalette::WindowText));
        p.drawText(rect().adjusted(49, 0, 0, 0), Qt::AlignVCenter | Qt::AlignLeft, text());
    }
};

QFrame *rule() {
    auto *line = new QFrame;
    line->setObjectName("rule");
    return line;
}
QPushButton *button(QString title, QString name = {}) {
    auto *b = new QPushButton(title);
    b->setObjectName(name);
    b->setCursor(Qt::PointingHandCursor);
    return b;
}
} // namespace

Settings::Settings(bool isWayland)
    : wayland(isWayland), hyprland(wayland && hyprlandSession()), gnome(wayland && !hyprland && gnomeSession()),
      config(QSettings::IniFormat, QSettings::UserScope, "Sovia", "Sovushka"),
      animation([this](const Frame &f) {
          if (desktop)
              desktop->present(f);
      }) {
    setWindowTitle("Sovushka Cursor");
    setObjectName("settings");
    setStyleSheet(currentTheme());
    setMinimumSize(406, 290);
    auto available = screen()->availableGeometry().size();
    resize(std::min(858, available.width() - 32), std::min(596, available.height() - 58));
    auto *layout = new QHBoxLayout(this);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(0);
    preview = new Field(false, style);
    auto *left = new QVBoxLayout(preview);
    left->setContentsMargins(12, 20, 12, 24);
    left->addStretch();
    help = new QLabel("Move, click or scroll here");
    help->setObjectName("help");
    help->setAttribute(Qt::WA_TransparentForMouseEvents);
    left->addWidget(help, 0, Qt::AlignHCenter);
    left->addSpacing(7);
    auto *previewButton = button("Full-screen preview", "fullPreview");
    left->addWidget(previewButton, 0, Qt::AlignHCenter);
    connect(previewButton, &QPushButton::clicked, this, &Settings::previewPointer);
    layout->addWidget(preview, 39);

    auto *scroll = new QScrollArea;
    scroll->setFrameShape(QFrame::NoFrame);
    scroll->setWidgetResizable(true);
    auto *form = new QWidget;
    form->setObjectName("form");
    scroll->setWidget(form);
    // Keep consent text, follow and quit outside the scroller on small and
    // scaled displays. The form remains scrollable by keyboard or touchpad.
    auto *panel = new QVBoxLayout;
    panel->setSpacing(0);
    panel->addWidget(scroll, 1);
    layout->addLayout(panel, 61);
    right = new QVBoxLayout(form);
    auto *top = new QHBoxLayout;
    auto *title = new QLabel("Settings");
    title->setObjectName("title");
    top->addWidget(title);
    top->addStretch();
    auto *options = button("Options", "options");
    top->addWidget(options);
    auto *reset = button("Restore defaults", "link");
    top->addWidget(reset);
    connect(reset, &QPushButton::clicked, this, [this] { restore(true); });
    right->addLayout(top);
    auto *dimensions = new QFormLayout;
    dimensions->setHorizontalSpacing(17);
    dimensions->setVerticalSpacing(12);
    dimensions->setLabelAlignment(Qt::AlignLeft | Qt::AlignVCenter);
    heightBox = dimension(dimensions, "Character height", 32, 320);
    ballBox = dimension(dimensions, "Ball diameter", 8, 64);
    right->addLayout(dimensions);
    right->addWidget(rule());
    auto pair = [&](QString heading, QPushButton *a, QPushButton *b, bool visible) {
        auto *row = new QHBoxLayout;
        auto *title = new QLabel(heading);
        title->setVisible(visible);
        row->addWidget(title);
        row->addStretch();
        auto *group = new QButtonGroup(this);
        for (auto *choice : {a, b}) {
            choice->setCheckable(true);
            choice->setVisible(visible);
            group->addButton(choice);
            row->addWidget(choice);
            connect(choice, &QPushButton::clicked, this, &Settings::change);
        }
        right->addLayout(row);
    };
    pair("Movement", hover = button("Follow"), commands = button("Click to move"), !wayland);
    pair("Animation", live = button("Live 3D"), baked = button("Baked"), true);
    modeNote = new QLabel;
    modeNote->setWordWrap(true);
    modeNote->setObjectName("note");
    right->addWidget(modeNote);
    right->addWidget(rule());
    auto *checks = new QGridLayout;
    checks->setVerticalSpacing(7);
    checks->setHorizontalSpacing(16);
    auto option = [&](QString label, int row, int column) {
        auto *box = new Switch(label);
        checks->addWidget(box, row, column);
        connect(box, &QCheckBox::toggled, this, &Settings::change);
        return box;
    };
    ball = option("Show red ball", 0, 0);
    effects = option("Action effects", 0, 1);
    reactions = option("Reactions", 1, 0);
    stories = option("Idle stories", 1, 1);
    right->addLayout(checks);
    right->addStretch();
    footer = new QVBoxLayout;
    panel->addLayout(footer);
    footer->addWidget(rule());
    notice = new QLabel;
    notice->setObjectName("note");
    notice->setWordWrap(true);
    footer->addWidget(notice);
    auto *bottom = new QHBoxLayout;
    auto *quit = button("Quit");
    connect(quit, &QPushButton::clicked, qApp, &QApplication::quit);
    toggle = button("Start desktop follow", "primary");
    connect(toggle, &QPushButton::clicked, this, &Settings::follow);
    bottom->addWidget(quit);
    compactPreview = button("Preview", "compactPreview");
    connect(compactPreview, &QPushButton::clicked, this, &Settings::previewPointer);
    bottom->addWidget(compactPreview);
    bottom->addStretch();
    bottom->addWidget(toggle);
    footer->addLayout(bottom);
    restore(false);
    explain({});

    tray.setToolTip("Sovushka Cursor");
    menu.addAction("Settings", this, &Settings::showSettings);
    action = menu.addAction("Start desktop follow", this, &Settings::follow);
    menu.addSeparator();
    services = std::make_unique<DesktopServices>(this, config, tray, menu, options);
    menu.addSeparator();
    menu.addAction("Quit", qApp, &QApplication::quit);
    tray.setContextMenu(&menu);
    connect(&tray, &QSystemTrayIcon::activated, this, [this](auto reason) {
        if (reason == QSystemTrayIcon::Trigger || reason == QSystemTrayIcon::DoubleClick)
            showSettings();
    });
    if (QSystemTrayIcon::isSystemTrayAvailable())
        tray.show();
}
Settings::~Settings() {
    tray.hide();
    tray.setContextMenu(nullptr);
    animation.stop();
    desktop.reset();
}
void Settings::changeEvent(QEvent *event) {
    QWidget::changeEvent(event);
    if (event->type() == QEvent::ApplicationPaletteChange) {
        setStyleSheet(currentTheme());
        if (services)
            services->updateIcon();
    }
}

void Settings::startAtLogin() {
    // Let the desktop load its compositor and extension before requesting
    // follow. A disabled or stale shortcut must not start a hidden process.
    QTimer::singleShot(2000, this, [this] {
        if (isVisible() || desktop)
            return;
        if (!DesktopServices::atLogin()) {
            QApplication::quit();
            return;
        }
        follow();
        if (desktop)
            return;
        // A compositor may still be starting. On a restricted /proc mount
        // GNOME may also need to identify the focused window instead of the
        // installed executable. Retry once, only while Settings has focus.
        const auto attempt = session;
        QTimer::singleShot(1100, this, [this, attempt] {
            if (session == attempt && !desktop && isActiveWindow() && DesktopServices::atLogin())
                follow();
        });
    });
}
bool Settings::canHide() const {
    // Hyprland does not minimize tiled windows. Only hide without a tray
    // when another launch can reopen this instance over the session bus.
    return (hyprland && relaunch) || (tray.isVisible() && QSystemTrayIcon::isSystemTrayAvailable());
}

void Settings::closeEvent(QCloseEvent *event) {
    if (desktop && canHide()) {
        event->ignore();
        hide();
        return;
    }
    event->accept();
    QApplication::quit();
}
void Settings::resizeEvent(QResizeEvent *event) {
    const bool narrow = width() < 710 || height() < 435;
    const bool compact = height() < 540 || width() < 785;
    preview->setVisible(!narrow);
    compactPreview->setVisible(narrow);
    const int margin = compact ? 14 : 28;
    const int pad = compact ? 10 : 22;
    right->setContentsMargins(margin, pad, margin, compact ? 5 : 12);
    right->setSpacing(compact ? 6 : 12);
    footer->setContentsMargins(margin, 0, margin, pad);
    footer->setSpacing(compact ? 6 : 12);
    notice->setMinimumHeight(compact ? 34 : 52);
    QWidget::resizeEvent(event);
}

QSpinBox *Settings::dimension(QFormLayout *layout, const QString &name, int min, int max) {
    auto *row = new QHBoxLayout;
    auto *slider = new QSlider(Qt::Horizontal);
    auto *value = new QSpinBox;
    slider->setAccessibleName(name);
    value->setAccessibleName(name);
    value->setButtonSymbols(QAbstractSpinBox::NoButtons);
    value->setAlignment(Qt::AlignCenter);
    value->setSuffix(" px");
    slider->setRange(min, max);
    value->setRange(min, max);
    row->addWidget(slider);
    row->addSpacing(6);
    row->addWidget(value);
    layout->addRow(name, row);
    connect(slider, &QSlider::valueChanged, value, &QSpinBox::setValue);
    connect(value, &QSpinBox::valueChanged, slider, &QSlider::setValue);
    connect(value, &QSpinBox::valueChanged, this, &Settings::change);
    return value;
}

Style Settings::preferences() {
    QSettings saved(QSettings::IniFormat, QSettings::UserScope, "Sovia", "Sovushka");
    Style s;
    s.height = std::clamp(saved.value("height", s.height).toInt(), 32, 320);
    s.diameter = std::clamp(saved.value("diameter", s.diameter).toInt(), 8, 64);
    s.ball = saved.value("ball", s.ball).toBool();
    s.effects = saved.value("effects", s.effects).toBool();
    s.commands = saved.value("commands", s.commands).toBool();
    s.reactions = saved.value("reactions", s.reactions).toBool();
    s.stories = saved.value("stories", s.stories).toBool();
    s.baked = saved.value("baked", s.baked).toBool();
    return s;
}

void Settings::restore(bool defaults) {
    restoring = true;
    Style s = defaults ? Style{} : preferences();
    heightBox->setValue(s.height);
    ballBox->setValue(s.diameter);
    ball->setChecked(s.ball);
    effects->setChecked(s.effects);
    (!wayland && s.commands ? commands : hover)->setChecked(true);
    reactions->setChecked(s.reactions);
    stories->setChecked(s.stories);
    (s.baked ? baked : live)->setChecked(true);
    restoring = false;
    change();
}
void Settings::change() {
    if (restoring)
        return;
    style = {uint16_t(heightBox->value()),
             uint16_t(ballBox->value()),
             ball->isChecked(),
             effects->isChecked(),
             !wayland && commands->isChecked(),
             baked->isChecked(),
             reactions->isChecked(),
             stories->isChecked()};
    config.setValue("height", style.height);
    config.setValue("diameter", style.diameter);
    config.setValue("ball", style.ball);
    config.setValue("effects", style.effects);
    config.setValue("baked", style.baked);
    config.setValue("reactions", style.reactions);
    config.setValue("stories", style.stories);
    if (!wayland)
        config.setValue("commands", style.commands);
    modeNote->setText(style.baked ? "Baked uses pre-rendered poses in eight directions."
                                  : "Live 3D animates each turn and footstep in real time.");
    preview->change(style);
    animation.change(style);
}

void Settings::explain(const QString &message) {
    if (!message.isEmpty())
        notice->setText(message);
    else if (!wayland)
        notice->setText("X11 · Follow responds to mouse movement, clicks and scrolling. "
                        "All input passes through to your other apps.");
    else if (hyprland)
        notice->setText("Hyprland · Start follow to share pointer position only. "
                        "Clicks and scrolling work in the preview.");
    else if (gnome)
        notice->setText("GNOME Wayland · Enable Sovushka Follow in Extensions first. "
                        "It reads pointer position only while following.");
    else
        notice->setText("Wayland · On KDE, Follow reads pointer position through a temporary KWin script. "
                        "Pause removes it. You can test effects in the preview.");
}
void Settings::stop(QString reason) {
    ++session;
    animation.stop();
    desktop.reset();
    preview->setFollowing(false);
    help->show();
    toggle->setText("Start desktop follow");
    action->setText(toggle->text());
    explain(reason);
}

void Settings::showSettings() {
    if (fullPreview) {
        fullPreview->raise();
        fullPreview->activateWindow();
        return;
    }
    // Wayland has no general request to unminimize a surface. Remap the
    // settings surface when a fresh launch reopens it from the taskbar.
    if (wayland && isVisible() && !isActiveWindow())
        hide();
    showNormal();
    raise();
    activateWindow();
}

void Settings::follow() {
    if (desktop) {
        stop();
        showSettings();
        return;
    }
    const auto current = ++session;
    desktop = gnome ? gnomeDesktop() : wayland ? waylandDesktop(hyprland) : x11Desktop();
    auto error = desktop->start(
        [this, current](int kind, QPoint p, Area area) {
            if (session != current)
                return;
            if (!animation.running()) {
                animation.start(style, area, p);
                if (hyprland)
                    QTimer::singleShot(0, this, [this, current] {
                        if (session == current && desktop)
                            following();
                    });
            }
            animation.event(kind, p, area);
        },
        [this, current](QString message) {
            QTimer::singleShot(0, this, [this, current, message] {
                if (session == current) {
                    stop(message);
                    showSettings();
                }
            });
        });
    if (!error.isEmpty()) {
        stop(error);
        showSettings();
        return;
    }
    toggle->setText("Pause follow");
    action->setText(toggle->text());
    if (hyprland) {
        // Keep Settings available while the compositor asks for permission.
        explain("Move your mouse. If Hyprland asks, allow cursorpos for Sovushka.");
        return;
    }
    following();
}

void Settings::following() {
    preview->setFollowing(true);
    help->hide();
    if (hyprland)
        explain("Following your pointer on Hyprland. Pause to stop sharing its position.");
    else if (gnome)
        explain("Following your pointer with GNOME Shell. Pause to stop sharing its position.");
    else
        explain(wayland ? "Following your pointer with KWin. Pause to remove the temporary script."
                        : "Following your pointer. The owl lets clicks pass through.");
    if (canHide())
        hide();
    else
        showMinimized();
}

void Settings::previewPointer() {
    if (fullPreview)
        return;
    const bool resume = bool(desktop);
    if (resume)
        stop();
    auto *field = new Field(true, style);
    fullPreview = field;
    field->setAttribute(Qt::WA_DeleteOnClose);
    connect(field, &QObject::destroyed, this, [this, resume] {
        // QWidget can emit destroyed() before its QPointer clears. Never try
        // to raise that closing full-screen window in place of Settings.
        fullPreview.clear();
        showSettings();
        if (resume)
            follow();
    });
    field->showFullScreen();
    hide();
}
