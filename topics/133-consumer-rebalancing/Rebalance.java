import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.TimeUnit;
import org.apache.kafka.clients.admin.Admin;
import org.apache.kafka.clients.admin.NewTopic;
import org.apache.kafka.clients.consumer.*;
import org.apache.kafka.clients.producer.*;
import org.apache.kafka.common.TopicPartition;
import org.apache.kafka.common.errors.RebalanceInProgressException;
import org.apache.kafka.common.serialization.StringDeserializer;
import org.apache.kafka.common.serialization.StringSerializer;

/** Two subscribers and an explicitly delayed callback, using a disposable broker. */
public class Rebalance {
    static final String TOPIC = "inventory";
    static final String GROUP = "stock-counter";
    static final TopicPartition PART = new TopicPartition(TOPIC, 0);
    static final Duration TIMEOUT = Duration.ofSeconds(15);

    static KafkaConsumer<String,String> consumer(String address, String id, int pollMs) {
        var p = new Properties();
        p.setProperty("bootstrap.servers", address);
        p.setProperty("client.id", id);
        p.setProperty("group.id", GROUP);
        p.setProperty("group.protocol", "classic");
        p.setProperty("enable.auto.commit", "false");
        p.setProperty("auto.offset.reset", "earliest");
        p.setProperty("session.timeout.ms", "6000");
        p.setProperty("heartbeat.interval.ms", "500");
        p.setProperty("max.poll.interval.ms", Integer.toString(pollMs));
        return new KafkaConsumer<>(p, new StringDeserializer(), new StringDeserializer());
    }

    static ConsumerRecord<String,String> read40(KafkaConsumer<String,String> c, boolean replay) {
        c.subscribe(List.of(TOPIC));
        long deadline = System.nanoTime() + Duration.ofSeconds(45).toNanos();
        while (System.nanoTime() < deadline) {
            for (var record : c.poll(Duration.ofMillis(200))) {
                if (replay && record.offset() != 40)
                    throw new AssertionError("unexpected restart offset " + record.offset());
                if (record.offset() == 40) return record;
            }
        }
        throw new AssertionError("record 40 was not delivered");
    }

    static String sink(String db, String... args) throws Exception {
        var cmd = new ArrayList<>(List.of("python3", "inventory.py", db));
        cmd.addAll(List.of(args));
        var process = new ProcessBuilder(cmd).redirectError(ProcessBuilder.Redirect.INHERIT).start();
        if (!process.waitFor(15, TimeUnit.SECONDS)) {
            process.destroyForcibly();
            throw new AssertionError("sink timeout");
        }
        var result = new String(process.getInputStream().readAllBytes()).trim();
        if (process.exitValue() != 0) throw new AssertionError("sink failed");
        return result;
    }

    static void expect(String actual, String expected) {
        if (!actual.equals(expected)) throw new AssertionError(actual + " != " + expected);
    }

    public static void main(String[] args) throws Exception {
        String address = args[0], db = Path.of(args[1]).toAbsolutePath().toString();
        var config = Map.<String,Object>of("bootstrap.servers", address);
        sink(db, "init");
        try (var admin = Admin.create(config);
             var producer = new KafkaProducer<>(config, new StringSerializer(), new StringSerializer());
             var a = consumer(address, "owner-A", 4000);
             var b = consumer(address, "owner-B", 60000)) {
            admin.createTopics(List.of(new NewTopic(TOPIC, 1, (short) 1))).all().get(30, TimeUnit.SECONDS);
            // The first 40 records are no-ops. Only the final record changes inventory.
            for (int i = 0; i <= 40; i++)
                producer.send(new ProducerRecord<>(TOPIC, "sku", i == 40 ? "5" : "0"));
            producer.flush();
            var held = read40(a, false);
            a.commitSync(Map.of(PART, new OffsetAndMetadata(40)), TIMEOUT);
            int oldGeneration = a.groupMetadata().generationId();

            // A stops polling while its captured record remains available to the callback.
            var again = read40(b, true);
            int newGeneration = b.groupMetadata().generationId();
            if (newGeneration <= oldGeneration) throw new AssertionError("expected a new generation");
            expect(sink(db, "install", "8"), "1");
            expect(sink(db, "attempt", "8", Long.toString(again.offset()), again.value()), "1");
            b.commitSync(Map.of(PART, new OffsetAndMetadata(41)), TIMEOUT);
            expect(sink(db, "attempt", "7", Long.toString(held.offset()), held.value()), "0");
            String error;
            try {
                a.commitSync(Map.of(PART, new OffsetAndMetadata(40)), TIMEOUT);
                throw new AssertionError("old offset commit succeeded");
            } catch (CommitFailedException | RebalanceInProgressException expected) {
                error = expected.getClass().getSimpleName();
            }
            long stored = admin.listConsumerGroupOffsets(GROUP).partitionsToOffsetAndMetadata()
                               .get(15, TimeUnit.SECONDS).get(PART).offset();
            if (stored != 41) throw new AssertionError("broker restart position " + stored);
            String stock = sink(db, "state");
            expect(stock, "8 41 15 20");
            System.out.printf("A_generation=%d B_generation=%d A_offset=%d B_offset=%d "
                    + "A_commit=%s broker_next=%d guarded=15 unguarded=20%n",
                    oldGeneration, newGeneration, held.offset(), again.offset(), error, stored);
        }
    }
}
