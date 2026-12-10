"""Browser regression checks for an existing demo; agent starts are intercepted.

Run with a Python environment containing Playwright and Chrome:
  python tests/research_dashboard.py --url http://localhost:8766 --output /tmp/yunpao-ui
The dashboard must serve a topic with a completed experiment and its plan snapshot.
The checks load the repository HTML against the live API, never start agents,
and never alter research artifacts.
"""
import argparse
import asyncio
import copy
import json
from pathlib import Path
from playwright.async_api import async_playwright


async def main(args):
    out = Path(args.output)
    out.mkdir(parents=True, exist_ok=True)
    async with async_playwright() as p:
        browser = await p.chromium.launch(channel="chrome", headless=True)
        context = await browser.new_context(viewport={"width": 1500, "height": 1000})
        response = await context.request.get(args.url + "/api/research/topics")
        topics = await response.json()
        slug = topics["topics"][0]["slug"]
        response = await context.request.get(args.url + "/api/research/state", params={"slug": slug})
        baseline = await response.json()
        assert baseline["artifacts"]["experiments"][0]["status"] == "complete"
        assert baseline["artifacts"]["experiments"][0]["matches_idea"] is True
        source = (Path(__file__).resolve().parents[1] / "src/gui/index.html").read_text()
        results = []
        for case in ["complete", "incomplete", "failed_after_success", "old_plan", "unknown_plan", "new_papers", "failed_ideas", "retry", "refine_retry", "start_card"]:
            state = copy.deepcopy(baseline)
            exp = state["artifacts"]["experiments"][0]
            runs = state["topic"]["runs"]
            last = runs[-1]
            feedback = 'Keep "quoted" text, apostrophes\' and <img src=x onerror="window.injected=true">.'
            if case == "incomplete":
                exp["status"] = "incomplete"
                exp["metrics"]["status"] = "incomplete"
            if case in ["failed_after_success", "retry"]:
                old = copy.deepcopy(exp)
                old["id"] = "earlier-success"
                state["artifacts"]["experiments"].append(old)
                exp["status"] = "failed"
                last["status"] = "failed"
                last["feedback"] = feedback
            if case == "old_plan":
                exp["matches_idea"] = False
            if case == "unknown_plan":
                exp["matches_idea"] = None
            if case == "new_papers":
                newer = copy.deepcopy(runs[0])
                newer.update(id="new-papers", stage="papers", status="done")
                runs.append(newer)
            if case == "failed_ideas":
                next(r for r in reversed(runs) if r["stage"] == "ideas")["status"] = "failed"
            if case == "refine_retry":
                last.update(stage="ideas", status="failed", refine=True, feedback=feedback)
            if case == "start_card":
                # Papers done, no ideas yet: the ideas page shows the start card.
                for key in ["candidates", "idea", "ideas_md"]:
                    state["artifacts"][key] = None
                state["artifacts"]["experiments"] = []
                state["topic"]["selected"] = None
                state["topic"]["runs"] = [r for r in runs if r["stage"] == "papers"]
            page = await context.new_page()
            await page.route(args.url + "/", lambda route: route.fulfill(body=source, content_type="text/html"))
            errors, requests = [], []
            page.on("pageerror", lambda error: errors.append(str(error)))
            await page.route("**/api/research/state?*", lambda route: route.fulfill(json=state))
            await page.route("**/api/research/events?*", lambda route: route.fulfill(json={"ok": True, "events": [], "next": 0, "running": False}))
            async def capture(route):
                requests.append(route.request.post_data_json)
                await route.fulfill(json={"ok": False, "message": "Intercepted by regression check"})
            await page.route("**/api/research/start", capture)
            await page.goto(args.url + "/")
            await page.wait_for_function("rs.state !== null")
            done = await page.evaluate("rsFlow(rs.state).done.experiments")
            assert done == (case == "complete"), (case, done)
            if case == "start_card":
                # The start card's button must send exactly one start request (it once threw first).
                await page.locator('.rs-stepper button[data-k="ideas"]').click()
                await page.get_by_role("button", name="开始想 idea →").click()
                await page.wait_for_function("rs.pendingStage === null")
                assert len(requests) == 1 and requests[0]["stage"] == "ideas", (case, requests)
                assert await page.get_by_role("button", name="开始想 idea →").is_enabled()
            else:
                assert await page.locator('.rs-stepper button[data-k="report"]').is_enabled()
            if case == "start_card":
                pass
            elif case in ["retry", "refine_retry"]:
                stage = "ideas" if case == "refine_retry" else "experiments"
                await page.locator(f'.rs-stepper button[data-k="{stage}"]').click()
                await page.get_by_role("button", name="重试", exact=True).click()
                await page.wait_for_function("rs.pendingStage === null")
                assert len(requests) == 1, (case, requests)
                assert requests[0]["feedback"] == feedback
                assert requests[0]["refine"] == (case == "refine_retry")
                assert not await page.evaluate("!!window.injected")
            else:
                await page.locator('.rs-stepper button[data-k="report"]').click()
                text = await page.locator(".rs-outcome").first.inner_text()
                if case == "incomplete":
                    assert "实验未完成" in text
                if case == "old_plan":
                    assert "旧方案" in text
                if case == "unknown_plan":
                    assert "缺少" in text
                assert await page.locator('.rs-tbl[tabindex="0"]').count() > 0
                assert await page.locator('.rs-tbl th:not([scope="col"])').count() == 0
                assert await page.locator('.rs-tbl table:not(:has(caption))').count() == 0
            assert not errors, (case, errors)
            await page.screenshot(path=str(out / f"{case}.png"))
            results.append(case)
            await page.close()

        for width, height in [(1280, 800), (768, 900), (390, 844)]:
            page = await context.new_page()
            await page.set_viewport_size({"width": width, "height": height})
            await page.route(args.url + "/", lambda route: route.fulfill(body=source, content_type="text/html"))
            await page.goto(args.url + "/")
            await page.wait_for_function("rs.state !== null")
            await page.locator('.rs-stepper button[data-k="report"]').click()
            bounds = await page.locator("#rs-main").bounding_box()
            assert bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width + 1, (width, bounds)
            table = page.locator(".rs-tbl").first
            await table.focus()
            assert await table.evaluate("el => document.activeElement === el")
            if width == 390:
                assert await table.evaluate("el => el.scrollWidth > el.clientWidth")
                await table.press("ArrowRight")
                await page.wait_for_timeout(150)
                assert await table.evaluate("el => el.scrollLeft > 0")
            await page.screenshot(path=str(out / f"report-{width}.png"))
            await page.emulate_media(reduced_motion="reduce")
            assert await page.evaluate("matchMedia('(prefers-reduced-motion: reduce)').matches")
            await page.close()
            results.append(f"viewport-{width}")
        await context.close()
        await browser.close()
        print(json.dumps({"passed": len(results), "checks": results}, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", default="http://localhost:8766")
    parser.add_argument("--output", default="/tmp/yunpao-dashboard-checks")
    asyncio.run(main(parser.parse_args()))
