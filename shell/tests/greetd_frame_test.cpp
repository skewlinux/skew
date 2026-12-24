// greetd-ipc(7) framing: 32-bit native length + JSON, split reads reassemble.
#include "GreetdClient.h"
#include <QJsonObject>
#include <cstdio>
#include <cstring>

int main()
{
    const QJsonObject msg{{QStringLiteral("type"), QStringLiteral("create_session")},
                          {QStringLiteral("username"), QStringLiteral("me")}};
    const QByteArray f = GreetdClient::frame(msg);
    quint32 len = 0;
    std::memcpy(&len, f.constData(), 4);
    if (len != quint32(f.size() - 4)) { std::puts("FAIL length"); return 1; }
    QByteArray buf = f.left(3);
    QJsonObject out;
    if (GreetdClient::takeMessage(buf, out)) { std::puts("FAIL partial header"); return 1; }
    buf = f.left(10);
    if (GreetdClient::takeMessage(buf, out)) { std::puts("FAIL partial body"); return 1; }
    buf = f + f;
    if (!GreetdClient::takeMessage(buf, out) || out != msg || buf != f) { std::puts("FAIL first"); return 1; }
    if (!GreetdClient::takeMessage(buf, out) || out != msg || !buf.isEmpty()) { std::puts("FAIL second"); return 1; }
    std::puts("PASS greetd framing");
    return 0;
}
