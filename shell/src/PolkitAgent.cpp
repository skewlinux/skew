#include "PolkitAgent.h"

#include <PolkitQt1/Agent/Session>
#include <PolkitQt1/Subject>

#include <QByteArray>
#include <QDebug>
#include <QFile>
#include <QLatin1Char>
#include <QStringLiteral>

#include <pwd.h>
#include <sys/types.h>
#include <unistd.h>

namespace {

constexpr char kObjectPath[] = "/org/skewlinux/PolkitAgent";
constexpr char kUnixUserPrefix[] = "unix-user:";
// Test hook: register for this process instead of the shell's own logind
// session, the same as `pkttyagent --process <pid>`. Lets the end-to-end
// test (scripts/polkit-agent-test.sh) answer a pkexec started by the test.
constexpr char kTestProcessEnv[] = "SKEW_POLKIT_AGENT_PROCESS";

// Display name for a uid: the real name from the passwd GECOS field, else the login.
QString displayNameForUid(uid_t uid) {
    const passwd* entry = getpwuid(uid);
    if (!entry) {
        return QString::number(static_cast<qulonglong>(uid));
    }
    const QString gecos = QString::fromUtf8(entry->pw_gecos).section(QLatin1Char(','), 0, 0).trimmed();
    return gecos.isEmpty() ? QString::fromUtf8(entry->pw_name) : gecos;
}

// Start time (clock ticks since boot, /proc/<pid>/stat field 22) of a process,
// or 0 when unreadable. polkit matches process subjects on it, as pkttyagent does.
quint64 processStartTime(qint64 pid) {
    QFile stat(QStringLiteral("/proc/%1/stat").arg(pid));
    if (!stat.open(QIODevice::ReadOnly)) {
        return 0;
    }
    const QByteArray line = stat.readAll();
    // The command name is in parentheses and may contain spaces: count from its end.
    const int close = line.lastIndexOf(')');
    if (close < 0) {
        return 0;
    }
    const QList<QByteArray> fields = line.mid(close + 2).split(' ');
    // Fields after the command start at field 3 (state), so field 22 is index 19.
    return fields.size() > 19 ? fields.at(19).toULongLong() : 0;
}

// uid of a polkit "unix-user:<uid>" identity, or -1 for any other kind.
long long unixUserId(const PolkitQt1::Identity& identity) {
    if (!identity.toString().startsWith(QLatin1String(kUnixUserPrefix))) {
        return -1;
    }
    PolkitQt1::Identity copy(identity);  // toUnixUserIdentity() is not const
    return static_cast<long long>(copy.toUnixUserIdentity().uid());
}

}  // namespace

PolkitAgent::PolkitAgent(QObject* parent) : PolkitQt1::Agent::Listener(parent) {}

PolkitAgent::~PolkitAgent() {
    dropSession();
    if (m_result) {
        // Shell is exiting: complete the request so polkit does not wait for us.
        m_result->setCompleted();
        m_result = nullptr;
    }
}

bool PolkitAgent::start() {
    const QByteArray testProcess = qgetenv(kTestProcessEnv);
    PolkitQt1::Subject subject;
    bool processSubject = false;
    if (!testProcess.isEmpty()) {
        bool ok = false;
        const qint64 pid = testProcess.toLongLong(&ok);
        if (ok && pid > 0) {
            const quint64 startTime = processStartTime(pid);
            if (startTime == 0) {
                qWarning() << "skew-shell: cannot read the start time of process" << pid
                           << "; polkit may not match the agent";
            }
            subject = PolkitQt1::UnixProcessSubject(pid, startTime);
            processSubject = true;
            qInfo() << "skew-shell: polkit agent test hook: registering for process" << pid;
        } else {
            qWarning() << "skew-shell: ignoring invalid" << kTestProcessEnv;
        }
    }
    if (!processSubject) {
        subject = PolkitQt1::UnixSessionSubject(qint64(getpid()));
    }

    if (!registerListener(subject, QString::fromLatin1(kObjectPath))) {
        qWarning() << "skew-shell: could not register a polkit authentication agent"
                   << "(no logind session, or polkitd is not running);"
                   << "admin password prompts will not appear in this session";
        return false;
    }
    qInfo() << "skew-shell: polkit authentication agent registered at" << kObjectPath;
    return true;
}

void PolkitAgent::initiateAuthentication(const QString& actionId,
                                         const QString& message,
                                         const QString& iconName,
                                         const PolkitQt1::Details& details,
                                         const QString& cookie,
                                         const PolkitQt1::Identity::List& identities,
                                         PolkitQt1::Agent::AsyncResult* result) {
    Q_UNUSED(iconName);
    Q_UNUSED(details);
    Request request{actionId, message, cookie, identities, result};
    if (m_active) {
        m_queue.append(request);
        return;
    }
    beginRequest(request);
}

bool PolkitAgent::initiateAuthenticationFinish() {
    return true;
}

void PolkitAgent::cancelAuthentication() {
    // polkit gave up on the request (its caller went away). It has already
    // finished its side, so the AsyncResult is not completed here.
    if (!m_active) {
        return;
    }
    auto* session = m_session.data();
    dropSession();
    if (session) {
        session->cancel();
    }
    m_result = nullptr;
    m_active = false;
    m_busy = false;
    m_prompt.clear();
    m_echo = false;
    m_error.clear();
    m_info.clear();
    m_identity = PolkitQt1::Identity();
    emit stateChanged();
    advanceQueue();
}

void PolkitAgent::respond(const QString& response) {
    if (!m_active || m_busy || !m_session) {
        return;
    }
    m_busy = true;
    m_error.clear();
    emit stateChanged();
    // The response goes straight into polkit's PAM conversation. It is not
    // kept, logged or forwarded anywhere else.
    m_session->setResponse(response);
}

void PolkitAgent::cancel() {
    if (!m_active) {
        return;
    }
    auto* session = m_session.data();
    dropSession();  // before cancel(): its completed() must not retry
    if (session) {
        session->cancel();
    }
    finishRequest(false);
}

void PolkitAgent::beginRequest(const Request& request) {
    m_actionId = request.actionId;
    m_message = request.message;
    m_cookie = request.cookie;
    m_result = request.result;
    m_attempts = 0;
    m_error.clear();
    m_info.clear();
    m_prompt.clear();
    m_echo = false;
    m_busy = true;
    m_active = true;

    if (!setIdentity(request.identities)) {
        // polkit only asks when it has an identity to check, so this is a
        // defensive refusal. Complete with an error and move on.
        qWarning() << "skew-shell: polkit request for" << m_actionId << "offered no unix user";
        m_active = false;
        m_busy = false;
        if (m_result) {
            m_result->setError(QStringLiteral("No account can authorise this action."));
            m_result->setCompleted();
            m_result = nullptr;
        }
        emit stateChanged();
        advanceQueue();
        return;
    }

    emit stateChanged();
    startSession();
}

void PolkitAgent::startSession() {
    dropSession();
    auto* session = new PolkitQt1::Agent::Session(m_identity, m_cookie, m_result, this);
    m_session = session;

    // Lambdas check m_session so signals from a session we dropped are ignored.
    connect(session, &PolkitQt1::Agent::Session::request, this,
            [this, session](const QString& prompt, bool echo) {
                if (session != m_session) {
                    return;
                }
                m_prompt = prompt;
                m_echo = echo;
                m_busy = false;
                emit stateChanged();
            });
    connect(session, &PolkitQt1::Agent::Session::completed, this,
            [this, session](bool gainedAuthorization) {
                if (session != m_session) {
                    return;
                }
                if (gainedAuthorization) {
                    finishRequest(true);
                } else {
                    attemptFailed();
                }
            });
    connect(session, &PolkitQt1::Agent::Session::showError, this,
            [this, session](const QString& text) {
                if (session != m_session) {
                    return;
                }
                m_error = text;
                emit stateChanged();
            });
    connect(session, &PolkitQt1::Agent::Session::showInfo, this,
            [this, session](const QString& text) {
                if (session != m_session) {
                    return;
                }
                m_info = text;
                emit stateChanged();
            });

    session->initiate();
}

void PolkitAgent::attemptFailed() {
    ++m_attempts;
    if (m_attempts >= kMaxAttempts) {
        m_error = QStringLiteral("Too many incorrect passwords.");
        finishRequest(false);
        return;
    }
    m_error = QStringLiteral("That password didn't work. Try again.");
    m_busy = true;
    emit stateChanged();
    startSession();  // polkit needs a fresh session for another try
}

void PolkitAgent::finishRequest(bool authorized) {
    dropSession();
    if (m_result) {
        auto* result = m_result;
        m_result = nullptr;
        // Completing without an error tells polkit the outcome; it grants
        // only if this session reported gainedAuthorization.
        result->setCompleted();
        if (!authorized) {
            qInfo() << "skew-shell: polkit authentication for" << m_actionId << "was not granted";
        }
    }
    m_active = false;
    m_busy = false;
    m_prompt.clear();
    m_echo = false;
    m_message.clear();
    m_actionId.clear();
    m_identityName.clear();
    m_identity = PolkitQt1::Identity();
    emit stateChanged();
    advanceQueue();
}

void PolkitAgent::dropSession() {
    if (m_session) {
        auto* session = m_session.data();
        m_session.clear();
        session->deleteLater();
    }
}

void PolkitAgent::advanceQueue() {
    if (m_active || m_queue.isEmpty()) {
        return;
    }
    const Request next = m_queue.takeFirst();
    beginRequest(next);
}

bool PolkitAgent::setIdentity(const PolkitQt1::Identity::List& identities) {
    const long long self = static_cast<long long>(getuid());
    bool haveChosen = false;
    bool haveFirstUser = false;
    PolkitQt1::Identity chosen;
    PolkitQt1::Identity firstUser;
    long long chosenUid = -1;
    long long firstUid = -1;

    for (const PolkitQt1::Identity& identity : identities) {
        const long long uid = unixUserId(identity);
        if (uid < 0) {
            continue;
        }
        if (uid == self) {
            chosen = identity;
            chosenUid = uid;
            haveChosen = true;
            break;
        }
        if (!haveFirstUser) {
            firstUser = identity;
            firstUid = uid;
            haveFirstUser = true;
        }
    }
    if (!haveChosen && haveFirstUser) {
        chosen = firstUser;
        chosenUid = firstUid;
        haveChosen = true;
    }
    if (!haveChosen) {
        return false;
    }

    m_identity = chosen;
    m_identityName = displayNameForUid(static_cast<uid_t>(chosenUid));
    return true;
}
