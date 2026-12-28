// SPDX-License-Identifier: MIT
#include <QApplication>
#include <QClipboard>
#include <QWidget>
#include <QKeyEvent>
#include <QDebug>

class View : public QWidget {
    void keyPressEvent(QKeyEvent *event) override
    {
        if (event->key() == Qt::Key_C)
            QApplication::clipboard()->setText(QStringLiteral("Ação do Qt 6"));
        else if (event->key() == Qt::Key_V)
            qInfo() << "Qt paste" << QApplication::clipboard()->text();
    }
};

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    app.setDesktopFileName("qt-clipboard");
    View view;
    view.setWindowTitle("Seven — Qt clipboard test");
    view.resize(600, 400);
    view.show();
    return app.exec();
}
