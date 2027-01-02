// Disposable native control, linked against the host's Qt.
#include <QApplication>
#include <QLabel>
int main(int argc, char **argv) {
    QApplication app(argc, argv);
    QLabel label(QString::fromUtf8("Graphics lab — Café, mañana"));
    label.setAlignment(Qt::AlignCenter);
    label.resize(800,600);
    label.show();
    return app.exec();
}
