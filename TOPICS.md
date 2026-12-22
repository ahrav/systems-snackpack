# Systems topics after 143

The [first 143 topic directories](topics/) keep their IDs. Each daily lesson uses
the next untaught ID, including when a prior lesson still has an open PR.
When the list runs out, append 50 new topics with consecutive IDs. Reuse a
previously saved batch on retry. Keep the last completed ID if an append fails.

144. Combining partial HTTP responses safely with strong validators and If-Range
145. PostgreSQL replication slots and WAL retention under consumer lag
146. Handling short vectored writes without duplicating a byte
147. Linux eventfd coalescing and lost wakeups in a reactor
148. Graceful HTTP/2 connection draining with GOAWAY and in-flight streams
149. Shared library symbol versioning and rolling ABI upgrades
150. Incremental snapshot storage with reflinks and copy-on-write space reservations
151. Correct cache invalidation when filesystem watch queues overflow
152. Unix domain socket descriptor passing and ownership on partial receive
153. Bounded memory for slow clients with multiplexed response buffers
154. Double mapping circular buffers across a virtual address boundary
155. Timer drift and missed periods under absolute and relative deadlines
156. Per-request accounting with Linux socket timestamping and delayed completions
157. TCP listen queue saturation and connection acceptance bursts
158. Scatter-gather DMA descriptor limits and bounce buffer selection
159. PCIe posted writes and device doorbell ordering
160. Polling NVMe completions under interrupt coalescing
161. Linux block integrity metadata and protection information
162. Online index builds under concurrent inserts and deletes
163. PostgreSQL visibility maps and index-only scan eligibility
164. Database deadlock victim selection and whole-transaction retries
165. Predicate locks and serialization anomalies under snapshot reads
166. Prepared statement plan reuse under parameter skew
167. Columnar predicate pushdown and page-level skipping
168. External sorting with bounded merge fan-in and temporary space
169. Distributed query exchange deadlocks with bounded channels
170. Column dictionary reconciliation across record batches
171. LSM range tombstone fragmentation across compaction boundaries
172. Write stalls from immutable memtable buildup
173. SSD endurance accounting with host and device write counters
174. Object versioning, delete markers and lifecycle cleanup
175. Sparse file replication with hole punching and zero ranges
176. Filesystem inode exhaustion and reserved space accounting
177. POSIX record locks versus open file description locks across fork and close
178. Partial record recovery in append-only segmented logs
179. Persistent queue truncation with independent readers
180. Snapshot installation while a replica receives live updates
181. Causal reads across asynchronous replica failover
182. Read repair under concurrent sibling updates
183. Load shedding with concurrency limits and bounded queues
184. Token accounting for variable-size batches in inference servers
185. GPU stream dependencies and safe reuse of host staging buffers
186. GPU memory fragmentation with stream-ordered allocation
187. Numerical reproducibility of parallel floating-point reductions
188. Kernel scheduling effects of nested thread pools
189. Thread-local destructor order and safe worker teardown
190. Rust async trait futures and dynamic dispatch allocation
191. Incremental decoding across fragmented UTF-8 buffers
192. Binary schema evolution with unknown fields and mixed-version writers
193. Time zone database changes and recurring wall-clock schedules
