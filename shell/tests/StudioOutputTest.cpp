#include "StudioOutput.h"

#include <QtTest>

class StudioOutputTest : public QObject {
    Q_OBJECT

private slots:
    void status() {
        QString error;
        const auto status = studio::parseStatus(
            R"({"schema":1,"name":"shop","root":"/p/shop","created":"2026-01-02","sha256":"ab",
                "trust":"untrusted","podman":true,
                "toolchains":[{"name":"rust","binary":"cargo","installed":false,"packages":["cargo","rustc"]}],
                "services":[{"name":"db","image":"postgres:16","ports":["127.0.0.1:5432:5432"],
                             "env_keys":["POSTGRES_PASSWORD"]}]})",
            &error);
        QVERIFY2(status.has_value(), qPrintable(error));
        QCOMPARE(status->value("trust").toString(), QStringLiteral("untrusted"));
        const auto service = status->value("services").toList().at(0).toMap();
        QCOMPARE(service.value("env_keys").toStringList(), QStringList{"POSTGRES_PASSWORD"});
        const auto toolchain = status->value("toolchains").toList().at(0).toMap();
        QCOMPARE(toolchain.value("installed").toBool(), false);
    }

    void statusRefusesWhatItDoesNotUnderstand() {
        const QByteArray bad[] = {
            "not json",
            "[]",
            R"({"schema":2})",
            R"({"schema":1,"name":"a"})",
            R"({"schema":1,"name":"a","root":"/a","sha256":"x","trust":"maybe","toolchains":[],"services":[]})",
            R"({"schema":1,"name":"a","root":"/a","sha256":"x","trust":"trusted"})",
        };
        for (const auto& json : bad) {
            QString error;
            QVERIFY2(!studio::parseStatus(json, &error).has_value(), json.constData());
            QVERIFY(!error.isEmpty());
        }
    }

    void serviceStates() {
        QString error;
        const auto states = studio::parseServiceStates(
            R"({"schema":1,"services":[{"name":"db","container":"skew-shop-db","state":"not created"},
                                       {"name":"web","container":"skew-shop-web","state":"running"}]})",
            &error);
        QVERIFY2(states.has_value(), qPrintable(error));
        QCOMPARE(states->value("db").toString(), QStringLiteral("not created"));
        QCOMPARE(states->value("web").toString(), QStringLiteral("running"));
        QVERIFY(!studio::parseServiceStates("{\"schema\":1}", &error).has_value());
    }

    void failures() {
        QCOMPARE(studio::failureText(1, "skew: no\n", ""), QStringLiteral("skew: no\n(exit code 1)"));
        QCOMPARE(studio::failureText(1, "skew: pkcon failed\n", "Fatal error\n"),
                 QStringLiteral("skew: pkcon failed\nFatal error\n(exit code 1)"));
        QCOMPARE(studio::failureText(3, "", ""), QStringLiteral("skew failed (exit code 3)."));
    }

    void projectNames() {
        QCOMPARE(studio::projectNameFor("My Shop_2!"), QStringLiteral("my-shop-2"));
        QCOMPARE(studio::projectNameFor("--x--"), QStringLiteral("x"));
        QCOMPARE(studio::projectNameFor(QString(60, 'a')).size(), 40);
        QCOMPARE(studio::projectNameFor("___"), QString());
    }
};

QTEST_MAIN(StudioOutputTest)
#include "StudioOutputTest.moc"
