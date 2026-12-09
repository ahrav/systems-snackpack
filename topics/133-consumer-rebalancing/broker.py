"""Run the handoff against a private, one-node Apache Kafka 4.1.0 KRaft broker."""
from contextlib import ExitStack
from pathlib import Path
import os
import shutil
import socket
import subprocess as sp
import sys
import tempfile
import time


def ports():
    with ExitStack() as stack:
        sockets = [stack.enter_context(socket.socket()) for _ in range(2)]
        for sock in sockets:
            sock.bind(("127.0.0.1", 0))
        return [sock.getsockname()[1] for sock in sockets]


def run(kafka, tmp):
    broker, controller = ports()
    address = f"127.0.0.1:{broker}"
    cfg = tmp / "broker.properties"
    cfg.write_text(f"""process.roles=broker,controller
node.id=1
controller.quorum.voters=1@127.0.0.1:{controller}
listeners=PLAINTEXT://{address},CONTROLLER://127.0.0.1:{controller}
advertised.listeners=PLAINTEXT://{address}
controller.listener.names=CONTROLLER
inter.broker.listener.name=PLAINTEXT
listener.security.protocol.map=CONTROLLER:PLAINTEXT,PLAINTEXT:PLAINTEXT
log.dirs={tmp}/data
offsets.topic.replication.factor=1
offsets.topic.num.partitions=1
group.initial.rebalance.delay.ms=0
group.min.session.timeout.ms=1000
""")
    env = dict(os.environ, LOG_DIR=str(tmp / "logs"), KAFKA_HEAP_OPTS="-Xms128m -Xmx384m")
    storage = kafka / "bin/kafka-storage.sh"
    cluster = sp.check_output([storage, "random-uuid"], text=True, env=env, timeout=30).strip()
    sp.run([storage, "format", "-t", cluster, "-c", cfg], check=True, env=env, timeout=45)
    script_dir = Path(__file__).resolve().parent
    jars = str(kafka / "libs/*")
    sp.run(["javac", "-proc:none", "-cp", jars, "-d", tmp, script_dir / "Rebalance.java"], check=True, timeout=30)
    with (tmp / "broker.log").open("w+") as log:
        process = sp.Popen([kafka / "bin/kafka-server-start.sh", cfg], env=env, stdout=log, stderr=log)
        try:
            for _ in range(200):
                if process.poll() is not None:
                    raise RuntimeError("broker exited during startup")
                try:
                    with socket.create_connection(("127.0.0.1", broker), 0.25):
                        break
                except OSError:
                    time.sleep(0.1)
            else:
                raise RuntimeError("broker listener timed out")
            sp.run(["java", "-cp", str(tmp) + os.pathsep + jars, "Rebalance", address, tmp / "stock.db"],
                   cwd=script_dir, check=True, timeout=120)
        except BaseException:
            log.seek(0)
            shutil.copyfileobj(log, sys.stderr)
            raise
        finally:
            process.terminate()
            try:
                process.wait(timeout=20)
            except sp.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="rebalance-") as scratch:
        run(Path(sys.argv[1]).resolve(), Path(scratch))
